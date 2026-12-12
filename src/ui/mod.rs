//! The window, built with GPUI and GPUI Component. Everything here only
//! renders [`state::AppState`] and turns clicks and keys into
//! [`crate::app::Intent`]s; the controller does the rest.

pub mod assets;
mod branches;
mod changes;
mod dialogs;
mod diff;
mod github;
mod history;
pub mod state;
pub mod theme;
mod view;
mod widgets;

use crate::app::{App as Controller, Intent};
use gpui::{
    App, AppContext as _, Bounds, KeyBinding, Menu, MenuItem, SharedString, TitlebarOptions, WindowBounds,
    WindowOptions, actions, point, px, size,
};
use state::UiHandle;
use std::sync::Arc;
use std::time::{Duration, Instant};

actions!(
    gitust,
    [
        OpenRepository,
        CloneRepository,
        CommandPalette,
        Settings,
        Refresh,
        Fetch,
        Pull,
        Push,
        Commit,
        StageAll,
        StashAll,
        Stashes,
        PopStash,
        OpenTerminal,
        ShowInFileManager,
        OpenOnGitHub,
        CreatePullRequest,
        NewBranch,
        SwitchBranch,
        GoChanges,
        GoHistory,
        GoBranches,
        GoGitHub,
        ThemeSystem,
        ThemeLight,
        ThemeDark,
        KeyboardShortcuts,
        About,
        ShowLog,
        GitustOnGitHub,
        Quit,
    ]
);

/// What a menu or shortcut action asks the controller for.
pub(crate) fn intent_of(action: &dyn gpui::Action) -> Option<Intent> {
    let a = action.as_any();
    macro_rules! map {
        ($($ty:ty => $intent:expr),* $(,)?) => {
            $(if a.is::<$ty>() { return Some($intent); })*
        };
    }
    map! {
        OpenRepository => Intent::OpenRepoDialog,
        CloneRepository => Intent::ShowClone(String::new()),
        CommandPalette => Intent::ShowDialog("palette".into()),
        Settings => Intent::ShowDialog("settings".into()),
        KeyboardShortcuts => Intent::ShowDialog("settings".into()),
        About => Intent::ShowDialog("about".into()),
        Refresh => Intent::Refresh,
        Fetch => Intent::Fetch,
        Pull => Intent::Pull,
        Push => Intent::Push,
        Commit => Intent::Commit,
        StageAll => Intent::StageAll,
        StashAll => Intent::Stash,
        Stashes => Intent::ShowStashes,
        PopStash => Intent::StashPop,
        OpenTerminal => Intent::OpenTerminal,
        ShowInFileManager => Intent::OpenInExplorer,
        OpenOnGitHub => Intent::OpenOnGitHub,
        CreatePullRequest => Intent::CreatePr,
        NewBranch => Intent::ShowDialog("new-branch".into()),
        SwitchBranch => Intent::ShowDialog("switch-branch".into()),
        GoChanges => Intent::Tab(0),
        GoHistory => Intent::Tab(1),
        GoBranches => Intent::Tab(2),
        GoGitHub => Intent::Tab(3),
        ThemeSystem => Intent::SetTheme(0),
        ThemeLight => Intent::SetTheme(1),
        ThemeDark => Intent::SetTheme(2),
        ShowLog => Intent::OpenLog,
        GitustOnGitHub => Intent::OpenUrl("https://github.com/Layfate/Gitust".into()),
    }
    None
}

/// The platform's main modifier: Cmd on macOS, Ctrl elsewhere.
macro_rules! mod_key {
    ($k:literal) => {
        if cfg!(target_os = "macos") { concat!("cmd-", $k) } else { concat!("ctrl-", $k) }
    };
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(mod_key!("o"), OpenRepository, None),
        KeyBinding::new(mod_key!("shift-n"), CloneRepository, None),
        KeyBinding::new(mod_key!("p"), CommandPalette, None),
        KeyBinding::new(mod_key!(","), Settings, None),
        KeyBinding::new("f5", Refresh, None),
        KeyBinding::new(mod_key!("shift-f"), Fetch, None),
        KeyBinding::new(mod_key!("shift-l"), Pull, None),
        KeyBinding::new(mod_key!("shift-p"), Push, None),
        KeyBinding::new(mod_key!("enter"), Commit, None),
        KeyBinding::new(mod_key!("shift-a"), StageAll, None),
        KeyBinding::new(mod_key!("shift-s"), StashAll, None),
        KeyBinding::new(mod_key!("`"), OpenTerminal, None),
        KeyBinding::new(mod_key!("shift-e"), ShowInFileManager, None),
        KeyBinding::new(mod_key!("shift-g"), OpenOnGitHub, None),
        KeyBinding::new(mod_key!("shift-r"), CreatePullRequest, None),
        KeyBinding::new(mod_key!("b"), NewBranch, None),
        KeyBinding::new(mod_key!("shift-b"), SwitchBranch, None),
        KeyBinding::new(mod_key!("1"), GoChanges, None),
        KeyBinding::new(mod_key!("2"), GoHistory, None),
        KeyBinding::new(mod_key!("3"), GoBranches, None),
        KeyBinding::new(mod_key!("4"), GoGitHub, None),
        KeyBinding::new(mod_key!("q"), Quit, None),
    ]);
}

/// What the menus depend on, so they are rebuilt only when it changes.
#[derive(Clone, PartialEq, Default)]
pub(crate) struct MenuState {
    has_repo: bool,
    remote: bool,
    upstream: bool,
    github: bool,
    stashes: bool,
    theme: i32,
}

impl MenuState {
    pub(crate) fn of(st: &state::AppState) -> Self {
        Self {
            has_repo: st.has_repo,
            remote: !st.remote.is_empty(),
            upstream: st.has_upstream,
            github: !st.github_slug.is_empty(),
            stashes: st.stash_count > 0,
            theme: st.theme_mode,
        }
    }
}

pub(crate) fn menus(m: &MenuState) -> Vec<Menu> {
    fn disable(it: MenuItem) -> MenuItem {
        match it {
            MenuItem::Action { name, action, os_action, checked, .. } => {
                MenuItem::Action { name, action, os_action, checked, disabled: true }
            }
            other => other,
        }
    }
    fn check(it: MenuItem, on: bool) -> MenuItem {
        match it {
            MenuItem::Action { name, action, os_action, disabled, .. } => {
                MenuItem::Action { name, action, os_action, checked: on, disabled }
            }
            other => other,
        }
    }
    let on = |it: MenuItem, enabled: bool| if enabled { it } else { disable(it) };
    vec![
        Menu::new("File").items([
            MenuItem::action("Open repository…", OpenRepository),
            MenuItem::action("Clone repository…", CloneRepository),
            MenuItem::separator(),
            MenuItem::action("Command palette", CommandPalette),
            MenuItem::action("Settings", Settings),
            MenuItem::separator(),
            MenuItem::action("Quit", Quit),
        ]),
        Menu::new("Repository").items([
            on(MenuItem::action("Refresh", Refresh), m.has_repo),
            on(MenuItem::action("Fetch", Fetch), m.has_repo && m.remote),
            on(MenuItem::action("Pull", Pull), m.has_repo && m.upstream),
            on(MenuItem::action(if m.upstream { "Push" } else { "Publish branch" }, Push), m.has_repo && m.remote),
            MenuItem::separator(),
            on(MenuItem::action("Commit", Commit), m.has_repo),
            on(MenuItem::action("Stage all", StageAll), m.has_repo),
            on(MenuItem::action("Stash all changes", StashAll), m.has_repo),
            on(MenuItem::action("Stashes…", Stashes), m.has_repo),
            on(MenuItem::action("Pop latest stash", PopStash), m.has_repo && m.stashes),
            MenuItem::separator(),
            on(MenuItem::action("Open in terminal", OpenTerminal), m.has_repo),
            on(MenuItem::action("Show in file manager", ShowInFileManager), m.has_repo),
            on(MenuItem::action("Open on GitHub", OpenOnGitHub), m.github),
            on(MenuItem::action("Create pull request", CreatePullRequest), m.github),
        ]),
        Menu::new("Branch").items([
            on(MenuItem::action("New branch…", NewBranch), m.has_repo),
            on(MenuItem::action("Switch branch…", SwitchBranch), m.has_repo),
        ]),
        Menu::new("View").items([
            on(MenuItem::action("Changes", GoChanges), m.has_repo),
            on(MenuItem::action("History", GoHistory), m.has_repo),
            on(MenuItem::action("Branches", GoBranches), m.has_repo),
            MenuItem::action("GitHub", GoGitHub),
            MenuItem::separator(),
            MenuItem::submenu(Menu::new("Theme").items([
                check(MenuItem::action("System", ThemeSystem), m.theme == 0),
                check(MenuItem::action("Light", ThemeLight), m.theme == 1),
                check(MenuItem::action("Dark", ThemeDark), m.theme == 2),
            ])),
        ]),
        Menu::new("Help").items([
            MenuItem::action("Keyboard shortcuts", KeyboardShortcuts),
            MenuItem::action("About Gitust", About),
            MenuItem::separator(),
            MenuItem::action("Show log file", ShowLog),
            MenuItem::action("Gitust on GitHub", GitustOnGitHub),
        ]),
    ]
}

pub(crate) fn install_menus(m: &MenuState, cx: &mut App) {
    gpui_component::GlobalState::global_mut(cx).set_app_menus(menus(m).into_iter().map(Menu::owned).collect());
    cx.set_menus(menus(m));
}

/// Opens the window and runs until it closes.
pub fn run(controller: Arc<Controller>, ui: UiHandle, initial: Option<std::path::PathBuf>, started: Instant) {
    gpui_platform::application().with_assets(assets::Assets).run(move |cx: &mut App| {
        // Before gpui_component::init, which already looks up the UI and mono
        // fonts: on a system without fonts GPUI panics if none resolves.
        #[cfg(target_os = "linux")]
        {
            let fonts = crate::linux::fallback_fonts();
            if !fonts.is_empty() {
                let fonts = fonts.into_iter().map(std::borrow::Cow::Owned).collect();
                if let Err(e) = cx.text_system().add_fonts(fonts) {
                    crate::log::error(&format!("couldn't load the built-in fonts: {e:#}"));
                }
            }
        }
        gpui_component::init(cx);
        bind_keys(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        // Menu items and shortcuts become intents, wherever focus is.
        macro_rules! route {
            ($($ty:ty),* $(,)?) => {$({
                let c = controller.clone();
                cx.on_action(move |a: &$ty, _| {
                    if let Some(i) = intent_of(a) {
                        c.dispatch(i);
                    }
                });
            })*};
        }
        route!(
            OpenRepository,
            CloneRepository,
            CommandPalette,
            Settings,
            Refresh,
            Fetch,
            Pull,
            Push,
            Commit,
            StageAll,
            StashAll,
            Stashes,
            PopStash,
            OpenTerminal,
            ShowInFileManager,
            OpenOnGitHub,
            CreatePullRequest,
            NewBranch,
            SwitchBranch,
            GoChanges,
            GoHistory,
            GoBranches,
            GoGitHub,
            ThemeSystem,
            ThemeLight,
            ThemeDark,
            KeyboardShortcuts,
            About,
            ShowLog,
            GitustOnGitHub,
        );

        controller.restore(initial);
        let (mode, menu_state) = {
            let st = ui.lock();
            (st.theme_mode, MenuState::of(&st))
        };
        theme::apply(mode, None, cx);
        install_menus(&menu_state, cx);

        let (saved, maximized) = controller.window_geometry();
        let (w, h) = saved.unwrap_or((1280.0, 800.0));
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        let options = WindowOptions {
            window_bounds: Some(if maximized {
                WindowBounds::Maximized(bounds)
            } else {
                WindowBounds::Windowed(bounds)
            }),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("Gitust")),
                appears_transparent: false,
                traffic_light_position: Some(point(px(9.), px(9.))),
            }),
            window_min_size: Some(size(px(940.), px(580.))),
            app_id: Some("gitust".into()),
            ..Default::default()
        };

        let (c, u) = (controller.clone(), ui.clone());
        let open = cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| view::MainView::new(c.clone(), u.clone(), window, cx));
            // Remember the window's size for next time.
            let c2 = c.clone();
            window.on_window_should_close(cx, move |window, _| {
                let (bounds, maximized) = match window.window_bounds() {
                    WindowBounds::Windowed(b) => (b, false),
                    WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
                };
                c2.save_window(f32::from(bounds.size.width), f32::from(bounds.size.height), maximized);
                true
            });
            cx.new(|cx| gpui_component::Root::new(view, window, cx))
        });

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let ui2 = ui.clone();
        cx.spawn(async move |cx| {
            if let Err(e) = open.await {
                crate::log::error(&format!("couldn't open the window: {e:#}"));
                cx.update(|cx| cx.quit());
                return;
            }
            ui2.update(|st| st.set_startup_time(format!("{} ms", started.elapsed().as_millis()).into()));
            // CI launch check: prove the window opens and the event loop runs, then quit.
            if let Some(secs) = std::env::var("GITUST_SMOKE_TEST").ok().and_then(|v| v.parse::<u64>().ok()) {
                cx.background_executor().timer(Duration::from_secs(secs)).await;
                let visible = cx.update(|cx| !cx.windows().is_empty());
                crate::log::info(&format!("smoke test: window visible = {visible}"));
                println!("smoke test: window visible = {visible}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
