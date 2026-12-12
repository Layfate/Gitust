//! The single bridge between the controller and the view. The controller owns
//! all logic and writes these fields (from any thread); the GPUI view only
//! renders them and forwards user intent as [`crate::app::Intent`]s.

use gpui::SharedString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct ChangeRow {
    pub header: bool,
    pub staged: bool,
    pub title: SharedString,
    pub count: i32,
    pub path: SharedString,
    pub name: SharedString,
    pub dir: SharedString,
    pub status: SharedString,
}

/// A run of a diff line: token class (0 plain, 1 keyword, 2 type, 3 string,
/// 4 number, 5 comment, 6 attribute, 7 function) and whether it's a changed word.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Seg {
    pub text: SharedString,
    pub tok: i32,
    pub emph: bool,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct DiffLine {
    /// 0 context, 1 add, 2 delete, 3 hunk, 4 file header, 5 note, 6 conflict marker, 7 ours, 8 theirs
    pub kind: i32,
    pub old_no: SharedString,
    pub new_no: SharedString,
    pub text: SharedString,
    /// Line staging: this +/- row can be picked, and whether it is.
    pub selectable: bool,
    pub selected: bool,
    /// Empty: draw `text` plainly.
    pub segs: Vec<Seg>,
}

/// One line of a History row's graph, from lane `from` to lane `to` in the
/// top or bottom half of the row, coloured like lane `color`.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct GraphEdge {
    pub from: u16,
    pub to: u16,
    pub top: bool,
    pub color: u16,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct CommitItem {
    pub id: SharedString,
    pub short_id: SharedString,
    pub summary: SharedString,
    pub author: SharedString,
    pub when: SharedString,
    pub refs: SharedString,
    pub unpushed: bool,
    pub merge: bool,
    /// Graph: lane of this commit's dot and the lines through the row.
    pub node: i32,
    pub edges: Vec<GraphEdge>,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct BranchItem {
    pub name: SharedString,
    pub is_head: bool,
    pub is_remote: bool,
    /// Tags are listed with branches; `upstream` then holds the tagged commit.
    pub is_tag: bool,
    pub upstream: SharedString,
    pub ahead: i32,
    pub behind: i32,
    pub when: SharedString,
    pub summary: SharedString,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct StashItem {
    pub index: i32,
    pub message: SharedString,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct RepoItem {
    pub name: SharedString,
    pub path: SharedString,
    pub pinned: bool,
    pub current: bool,
    pub missing: bool,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct GhRepoItem {
    pub full_name: SharedString,
    pub description: SharedString,
    pub private: bool,
    pub fork: bool,
    pub archived: bool,
    pub stars: SharedString,
    pub language: SharedString,
    pub updated: SharedString,
    pub clone_url: SharedString,
    pub html_url: SharedString,
    pub local_path: SharedString,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct GhItem {
    /// "pr" | "issue" | "notification"
    pub kind: SharedString,
    pub title: SharedString,
    pub subtitle: SharedString,
    /// "open" | "closed" | "merged" | "draft" | reason for notifications
    pub state: SharedString,
    pub url: SharedString,
    pub unread: bool,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct PaletteItem {
    pub id: SharedString,
    pub label: SharedString,
    pub hint: SharedString,
    pub group: SharedString,
}

/// Declares the state struct with a Slint-style `get_x`/`set_x` pair per field,
/// so controller code reads the same as before.
macro_rules! state {
    ($( $(#[$m:meta])* $name:ident : $ty:ty = $default:expr ),* $(,)?) => {
        pub struct AppState {
            $( $(#[$m])* pub $name: $ty, )*
        }

        impl Default for AppState {
            fn default() -> Self {
                Self { $( $name: $default, )* }
            }
        }

        paste::paste! {
            #[allow(dead_code)]
            impl AppState {
                $(
                    pub fn [<get_ $name>](&self) -> $ty { self.$name.clone() }
                    pub fn [<set_ $name>](&mut self, v: $ty) { self.$name = v; }
                )*
            }
        }
    };
}

state! {
    // ---- repository ----
    has_repo: bool = false,
    repo_name: SharedString = SharedString::default(),
    repo_path: SharedString = SharedString::default(),
    branch: SharedString = SharedString::default(),
    detached: bool = false,
    unborn: bool = false,
    has_upstream: bool = false,
    upstream: SharedString = SharedString::default(),
    remote: SharedString = SharedString::default(),
    ahead: i32 = 0,
    behind: i32 = 0,
    repo_state: SharedString = SharedString::default(),
    github_slug: SharedString = SharedString::default(),
    stash_count: i32 = 0,
    stashes: Vec<StashItem> = Vec::new(),
    /// HEAD commit, and whether it can be undone (it has a parent).
    head_id: SharedString = SharedString::default(),
    head_undoable: bool = false,
    last_fetched: SharedString = SharedString::default(),
    repo_loading: bool = false,
    recent: Vec<RepoItem> = Vec::new(),

    // ---- changes ----
    changes: Vec<ChangeRow> = Vec::new(),
    staged_count: i32 = 0,
    unstaged_count: i32 = 0,
    conflicted_count: i32 = 0,
    selected_path: SharedString = SharedString::default(),
    selected_staged: bool = false,
    commit_summary: SharedString = SharedString::default(),
    commit_body: SharedString = SharedString::default(),
    amend: bool = false,

    // ---- diff panel (shared by Changes and History) ----
    diff: Vec<DiffLine> = Vec::new(),
    /// Bumped whenever `diff` is replaced by a different diff: the view
    /// scrolls back to the top.
    diff_rev: u64 = 0,
    diff_title: SharedString = SharedString::default(),
    diff_dir: SharedString = SharedString::default(),
    diff_status: SharedString = SharedString::default(),
    diff_adds: i32 = 0,
    diff_dels: i32 = 0,
    diff_files: i32 = 0,
    diff_max_chars: i32 = 0,
    diff_loading: bool = false,
    diff_truncated: bool = false,
    diff_too_large: SharedString = SharedString::default(),
    diff_binary: bool = false,
    /// Line staging. The key names the exact diff ("staged:fingerprint:path");
    /// a refresh that produces the same key keeps the selection.
    diff_select_key: SharedString = SharedString::default(),
    diff_can_select: bool = false,
    diff_selected_count: i32 = 0,
    diff_anchor: i32 = -1,

    // ---- history ----
    commits: Vec<CommitItem> = Vec::new(),
    /// Lanes in the History graph (0 while filtering, when it's hidden).
    graph_lanes: i32 = 0,
    commits_loading: bool = false,
    commits_exhausted: bool = false,
    selected_commit: SharedString = SharedString::default(),
    detail_summary: SharedString = SharedString::default(),
    detail_body: SharedString = SharedString::default(),
    detail_meta: SharedString = SharedString::default(),

    // ---- branches ----
    branches: Vec<BranchItem> = Vec::new(),

    // ---- GitHub ----
    gh_signed_in: bool = false,
    gh_login: SharedString = SharedString::default(),
    gh_loading: bool = false,
    gh_error: SharedString = SharedString::default(),
    gh_tab: i32 = 0,
    gh_this_repo: bool = true,
    gh_repos: Vec<GhRepoItem> = Vec::new(),
    gh_items: Vec<GhItem> = Vec::new(),
    device_flow_available: bool = false,
    device_code: SharedString = SharedString::default(),
    device_url: SharedString = SharedString::default(),
    signing_in: bool = false,
    /// Open pull request for the current branch ("PR #12"), its URL and CI state
    /// ("passing" | "failing" | "running" | "").
    branch_pr_label: SharedString = SharedString::default(),
    branch_pr_url: SharedString = SharedString::default(),
    branch_pr_checks: SharedString = SharedString::default(),
    // Create pull request dialog.
    pr_title: SharedString = SharedString::default(),
    pr_body: SharedString = SharedString::default(),
    pr_base: SharedString = SharedString::default(),
    pr_draft: bool = false,
    /// Every signed-in account (active first), whether one is being added, and
    /// whether the open repository always uses the active one.
    gh_accounts: Vec<SharedString> = Vec::new(),
    gh_adding_account: bool = false,
    gh_account_pinned: bool = false,

    // ---- chrome ----
    tab: i32 = 0,
    status_text: SharedString = SharedString::default(),
    status_error: bool = false,
    busy: bool = false,
    busy_text: SharedString = SharedString::default(),
    busy_progress: f32 = -1.0,
    busy_cancellable: bool = false,
    dialog: SharedString = SharedString::default(),
    confirm_title: SharedString = SharedString::default(),
    confirm_text: SharedString = SharedString::default(),
    confirm_button: SharedString = SharedString::default(),
    confirm_danger: bool = false,
    clone_url: SharedString = SharedString::default(),
    clone_dest: SharedString = SharedString::default(),
    clone_root: SharedString = SharedString::default(),
    /// 0 system, 1 light, 2 dark.
    theme_mode: i32 = 0,
    version: SharedString = SharedString::default(),
    /// Set when a newer release exists (daily check, Settings → Updates).
    update_version: SharedString = SharedString::default(),
    update_url: SharedString = SharedString::default(),
    update_check: bool = true,
    startup_time: SharedString = SharedString::default(),
    palette_items: Vec<PaletteItem> = Vec::new(),
    palette_index: i32 = 0,
    error_detail: SharedString = SharedString::default(),
    history_query: SharedString = SharedString::default(),
    branch_query: SharedString = SharedString::default(),
    gh_query: SharedString = SharedString::default(),
    new_branch_name: SharedString = SharedString::default(),
    // Generic name/message dialog (create tag, rename branch).
    input_title: SharedString = SharedString::default(),
    input_label: SharedString = SharedString::default(),
    input_value: SharedString = SharedString::default(),
    input_hint: SharedString = SharedString::default(),
    input_button: SharedString = SharedString::default(),
    input_has_message: bool = false,
    input_message: SharedString = SharedString::default(),
    /// Non-empty while this repository's config/hooks run programs and it isn't trusted yet.
    untrusted_summary: SharedString = SharedString::default(),
    /// Resizable left column of the Changes and History views (logical px).
    changes_width: f32 = 360.0,
    history_width: f32 = 380.0,
}

/// Shared handle to the view state. Writers lock, change fields and wake the
/// window, which redraws on its next frame (many writes, one redraw).
#[derive(Clone)]
pub struct UiHandle {
    state: Arc<Mutex<AppState>>,
    waker: Arc<Waker>,
}

#[derive(Default)]
struct Waker {
    pending: AtomicBool,
    send: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

impl UiHandle {
    pub fn new() -> Self {
        Self { state: Arc::new(Mutex::new(AppState::default())), waker: Arc::new(Waker::default()) }
    }

    pub fn lock(&self) -> MutexGuard<'_, AppState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Changes the state and asks the window to redraw.
    pub fn update<R>(&self, f: impl FnOnce(&mut AppState) -> R) -> R {
        let r = f(&mut self.lock());
        self.wake();
        r
    }

    pub fn wake(&self) {
        if self.waker.pending.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(send) = self.waker.send.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            send();
        }
    }

    /// Called by the window once it can redraw: `send` must schedule a redraw
    /// on the UI thread, which then calls [`UiHandle::woken`].
    pub fn set_waker(&self, send: impl Fn() + Send + Sync + 'static) {
        *self.waker.send.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(send));
        self.waker.pending.store(false, Ordering::Release);
        send_now(&self.waker);
    }

    /// The window is about to read the state for a redraw.
    pub fn woken(&self) {
        self.waker.pending.store(false, Ordering::Release);
    }
}

fn send_now(w: &Waker) {
    if let Some(send) = w.send.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        send();
    }
}
