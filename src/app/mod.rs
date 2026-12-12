//! Application controller. Owns state, runs every blocking or network task on
//! the Tokio runtime, and writes the results into the view state
//! ([`crate::ui::state::AppState`]), which wakes the window to redraw.
//!
//! Rules: the UI thread never touches git/network/disk; repository mutations
//! are serialised by `op_lock`; stale async results are dropped via sequence
//! numbers; nothing polls in the background.

use crate::cli::{self, Cancelled};
use crate::git::{self, FileChange};
use crate::github;
use crate::ops::{self, GitFailure, blocking, git_ok};
use crate::store::Store;
use crate::ui::state::{
    AppState, BranchItem, ChangeRow, CommitItem, DiffLine, GhItem, GhRepoItem, GraphEdge, PaletteItem, RepoItem, Seg,
    UiHandle,
};
use crate::util;
use crate::watch::{self, RepoWatcher};
use anyhow::{Result, anyhow};
use gpui::SharedString;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::Notify;

const HISTORY_PAGE: usize = 300;
const GH_STALE_SECS: i64 = 180;

// ───────────────────────────── state ─────────────────────────────

/// One diff row as the controller keeps it; becomes a view `DiffLine` when shown.
#[derive(Clone, Default)]
struct Row {
    kind: i32,
    old_no: SharedString,
    new_no: SharedString,
    text: SharedString,
    selectable: bool,
    segs: Vec<crate::highlight::Seg>,
}

impl Row {
    fn into_line(self) -> DiffLine {
        DiffLine {
            kind: self.kind,
            old_no: self.old_no,
            new_no: self.new_no,
            text: self.text,
            selectable: self.selectable,
            selected: false,
            segs: self.segs.into_iter().map(|g| Seg { text: g.text.into(), tok: g.tok as i32, emph: g.emph }).collect(),
        }
    }
}

#[derive(Clone, Default)]
struct DiffPayload {
    lines: Vec<Row>,
    title: String,
    dir: String,
    status: String,
    adds: i32,
    dels: i32,
    files: i32,
    max_chars: i32,
    truncated: bool,
    too_large: String,
    binary: bool,
    // commit detail
    summary: String,
    body: String,
    meta: String,
    /// Line staging key: "staged:fingerprint:path", empty when unsupported.
    select_key: String,
}

impl DiffPayload {
    fn from_view(v: git::DiffView) -> Self {
        let num = |n: Option<u32>| n.map(|n| SharedString::from(n.to_string())).unwrap_or_default();
        let selectable = v.fingerprint.is_some();
        Self {
            lines: v
                .lines
                .into_iter()
                .map(|l| Row {
                    kind: l.kind,
                    old_no: if l.kind == git::kind::FILE { l.tag.into() } else { num(l.old_no) },
                    new_no: num(l.new_no),
                    selectable: selectable && l.pos.is_some() && (l.kind == git::kind::ADD || l.kind == git::kind::DEL),
                    segs: l.segs,
                    text: l.text.into(),
                })
                .collect(),
            adds: v.adds as i32,
            dels: v.dels as i32,
            files: v.files as i32,
            max_chars: v.max_chars as i32,
            truncated: v.truncated,
            too_large: v.too_large.map(util::human_bytes).unwrap_or_default(),
            binary: v.binary,
            ..Default::default()
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
enum PaletteMode {
    #[default]
    All,
    Branches,
}

enum Pending {
    Discard(String),
    DeleteBranch(String),
    Merge(String),
    Checkout { name: String, remote: bool },
    Revert(String),
    Amend,
    Trust,
    TakeSide { path: String, mine: bool },
    DiscardLines { key: String, rows: Vec<usize> },
    Abort(String),
    CherryPick(String),
    UndoCommit,
    DeleteTag(String),
    DropStash(usize),
}

fn select_key(change: &FileChange, fingerprint: u64) -> String {
    format!("{}:{fingerprint:016x}:{}", u8::from(change.staged), change.path)
}

fn parse_select_key(key: &str) -> Option<(bool, u64, &str)> {
    let (staged, rest) = key.split_once(':')?;
    let (fp, path) = rest.split_once(':')?;
    Some((staged == "1", u64::from_str_radix(fp, 16).ok()?, path))
}

/// Stable identity of a repository's "runs programs" findings, so trusting it
/// once doesn't cover settings added later.
fn trust_token(findings: &[String]) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    findings.hash(&mut h);
    format!("{:016x}", h.finish())
}

#[derive(Default)]
struct State {
    repo: Option<PathBuf>,
    summary: Option<git::Summary>,
    tab: i32,
    selected: Option<FileChange>,
    force_full_diff: bool,
    changes_diff: Option<DiffPayload>,
    commit_diff: Option<DiffPayload>,
    selected_commit: Option<String>,
    commits: Vec<git::CommitInfo>,
    commits_loading: bool,
    commits_exhausted: bool,
    history_gen: u64,
    history_query: String,
    branches: Vec<git::BranchInfo>,
    tags: Vec<git::TagInfo>,
    /// What the shared name dialog is for.
    input: Option<workflow::Input>,
    branch_query: String,
    watcher: Option<RepoWatcher>,
    /// Config/hooks that run programs, until the user trusts this repository.
    untrusted: Vec<String>,
    last_fetch: HashMap<PathBuf, i64>,
    recents: Vec<RepoItem>,
    // GitHub
    gh: Option<octocrab::Octocrab>,
    gh_login: String,
    gh_repos: Vec<github::Repo>,
    gh_local: HashMap<String, String>,
    gh_items: Vec<github::Item>,
    gh_query: String,
    gh_tab: i32,
    gh_this_repo: bool,
    gh_loaded: HashMap<String, i64>,
    gh_seq: u64,
    device_cancel: Option<Arc<Notify>>,
    // dialogs
    pending: Option<Pending>,
    palette_mode: PaletteMode,
    clone_root: PathBuf,
}

pub struct App {
    view: UiHandle,
    rt: tokio::runtime::Handle,
    store: Mutex<Store>,
    state: Mutex<State>,
    op_lock: tokio::sync::Mutex<()>,
    cancel: Mutex<Option<Arc<Notify>>>,
    file_seq: AtomicU64,
    commit_seq: AtomicU64,
    refreshing: AtomicBool,
    refresh_again: AtomicBool,
}

/// Replaces a list in the view state (its scroll position is the view's and stays).
macro_rules! set_model {
    ($st:expr, $get:ident, $set:ident, $v:expr) => {
        $st.$set($v)
    };
}

fn sh(v: impl Into<SharedString>) -> SharedString {
    v.into()
}

fn is_http_url(u: &str) -> bool {
    u.starts_with("https://") || u.starts_with("http://")
}

/// Extensions that would *run* rather than open — repositories are untrusted.
fn is_executable_like(path: &Path) -> bool {
    const RISKY: &[&str] = &[
        "exe",
        "bat",
        "cmd",
        "com",
        "ps1",
        "psm1",
        "vbs",
        "vbe",
        "js",
        "jse",
        "wsf",
        "wsh",
        "msi",
        "msp",
        "lnk",
        "scr",
        "hta",
        "cpl",
        "reg",
        "jar",
        "sh",
        "bash",
        "command",
        "app",
        "url",
        "pif",
        "appref-ms",
        "application",
    ];
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).is_some_and(|e| RISKY.contains(&e.as_str()))
}

fn encode_branch(b: &str) -> String {
    b.split('/').map(util::percent_encode).collect::<Vec<_>>().join("/")
}

impl App {
    pub fn new(view: UiHandle, rt: tokio::runtime::Handle, store: Store) -> Arc<Self> {
        let clone_root = store.get("clone_root").map(PathBuf::from).unwrap_or_else(|| {
            dirs::document_dir().or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir).join("GitHub")
        });
        Arc::new(Self {
            view,
            rt,
            store: Mutex::new(store),
            state: Mutex::new(State { clone_root, gh_this_repo: true, ..Default::default() }),
            op_lock: tokio::sync::Mutex::new(()),
            cancel: Mutex::new(None),
            file_seq: AtomicU64::new(0),
            commit_seq: AtomicU64::new(0),
            refreshing: AtomicBool::new(false),
            refresh_again: AtomicBool::new(false),
        })
    }

    fn st(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn db(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn repo(&self) -> Option<PathBuf> {
        self.st().repo.clone()
    }

    /// Changes the view state and wakes the window. Callable from any thread;
    /// never call it while `f` would take the controller's own `st()` lock.
    fn ui(&self, f: impl FnOnce(&mut AppState)) {
        self.view.update(f);
    }

    /// Reads the view state (e.g. what the user typed).
    fn read<R>(&self, f: impl FnOnce(&AppState) -> R) -> R {
        f(&self.view.lock())
    }

    fn spawn(&self, f: impl Future<Output = ()> + Send + 'static) {
        self.rt.spawn(f);
    }

    fn info(&self, msg: impl Into<String>) {
        let m = msg.into();
        self.ui(move |st| {
            st.set_status_text(m.into());
            st.set_status_error(false);
        });
    }

    fn fail(&self, e: anyhow::Error) {
        let (summary, detail) = match e.downcast_ref::<GitFailure>() {
            Some(g) => (g.summary.clone(), g.detail.clone()),
            None => (format!("{e:#}"), format!("{e:?}")),
        };
        crate::log::error(&format!("{summary}\n{detail}"));
        self.ui(move |st| {
            st.set_status_text(summary.into());
            st.set_error_detail(detail.into());
            st.set_status_error(true);
        });
    }

    // ───────────────────────── startup / wiring ─────────────────────────

    /// The window size saved last time (logical px, if sensible) and whether it was maximized.
    pub fn window_geometry(&self) -> (Option<(f32, f32)>, bool) {
        let db = self.db();
        let w = db.get("win_w").and_then(|v| v.parse::<f32>().ok());
        let h = db.get("win_h").and_then(|v| v.parse::<f32>().ok());
        let size = match (w, h) {
            (Some(w), Some(h)) if w >= 900.0 && h >= 560.0 => Some((w, h)),
            _ => None,
        };
        (size, db.get("win_max").as_deref() == Some("1"))
    }

    /// `initial` (from the command line) wins over the last opened repository.
    pub fn restore(self: &Arc<Self>, initial: Option<PathBuf>) {
        let (theme, last_repo, widths) = {
            let db = self.db();
            let width = |key: &str| db.get(key).and_then(|v| v.parse::<f32>().ok()).map(|w| w.clamp(260.0, 720.0));
            (
                db.get("theme").and_then(|v| v.parse().ok()).unwrap_or(0),
                db.get("last_repo"),
                (width("changes_width"), width("history_width")),
            )
        };
        let clone_root = self.st().clone_root.display().to_string();
        self.ui(move |st| {
            st.set_theme_mode(theme);
            if let Some(w) = widths.0 {
                st.set_changes_width(w);
            }
            if let Some(w) = widths.1 {
                st.set_history_width(w);
            }
            st.set_version(env!("CARGO_PKG_VERSION").into());
            st.set_clone_root(clone_root.into());
            st.set_device_flow_available(github::device_client_id().is_some());
            st.set_status_text("Ready".into());
        });

        self.push_recents();
        match initial {
            Some(p) => self.open_repo(p, true),
            None => {
                if let Some(p) = last_repo {
                    self.open_repo(PathBuf::from(p), false);
                }
            }
        }
        self.gh_restore_session();
        let (enabled, last) = {
            let db = self.db();
            (
                db.get("update_check").as_deref() != Some("0"),
                db.get("update_last").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0),
            )
        };
        self.ui(move |st| st.set_update_check(enabled));
        if enabled && util::now() - last > 86_400 {
            self.check_updates(false);
        }
    }

    /// Asks GitHub for the latest release (at most daily unless `manual`).
    /// Only shows a link; nothing is downloaded or installed.
    fn check_updates(self: &Arc<Self>, manual: bool) {
        let app = self.clone();
        self.spawn(async move {
            match github::latest_release().await {
                Ok(found) => {
                    let _ = app.db().set("update_last", &util::now().to_string());
                    match found.filter(|(tag, _)| util::is_newer_version(tag, env!("CARGO_PKG_VERSION"))) {
                        Some((tag, url)) => {
                            let version = tag.trim_start_matches('v').to_string();
                            crate::log::info(&format!("update available: {version}"));
                            app.ui(move |st| {
                                st.set_update_version(version.into());
                                st.set_update_url(url.into());
                            });
                        }
                        None if manual => {
                            app.info(format!("Gitust {} is the latest version", env!("CARGO_PKG_VERSION")))
                        }
                        None => {}
                    }
                }
                Err(e) if manual => app.fail(e.context("Couldn't check for updates")),
                Err(e) => crate::log::info(&format!("update check skipped: {e:#}")),
            }
        });
    }

    pub fn save_window(&self, width: f32, height: f32, maximized: bool) {
        let db = self.db();
        let _ = db.set("win_max", if maximized { "1" } else { "0" });
        if !maximized {
            let _ = db.set("win_w", &width.round().to_string());
            let _ = db.set("win_h", &height.round().to_string());
        }
    }

    /// Everything the view asks for. Runs on the UI thread and returns quickly:
    /// slow work goes to the runtime.
    pub fn dispatch(self: &Arc<Self>, intent: Intent) {
        use Intent as I;
        match intent {
            I::OpenRepoDialog => self.pick_repo(),
            I::OpenRepo(p) => self.open_repo(PathBuf::from(p), true),
            I::RemoveRecent(p) => {
                let _ = self.db().remove_recent(&p);
                self.push_recents();
            }
            I::TogglePin(p) => {
                let _ = self.db().toggle_pin(&p);
                self.push_recents();
            }
            I::Refresh => self.schedule_refresh(),
            I::SelectChange(p, staged) => self.select_change(&p, staged),
            I::Stage(p) => self.stage(vec![p], true),
            I::Unstage(p) => self.stage(vec![p], false),
            I::StageAll => self.stage_all(true),
            I::UnstageAll => self.stage_all(false),
            I::Discard(p) => self.confirm(
                Pending::Discard(p.clone()),
                "Discard changes?",
                &format!("Your unstaged edits to {p} will be permanently lost. Staged changes are kept."),
                "Discard changes",
                true,
            ),
            I::LoadFullDiff => {
                let sel = {
                    let mut s = self.st();
                    s.force_full_diff = true;
                    s.selected.clone()
                };
                if let Some(c) = sel {
                    self.load_file_diff(c, true);
                }
            }
            I::Commit => self.commit(false),
            I::AmendToggled(on) => self.amend_toggled(on),
            I::Stash => self.stash(),
            I::StashPop => self.stash_pop(),
            I::SelectCommit(id) => self.select_commit(id),
            I::RevertCommit(id) => self.confirm(
                Pending::Revert(id.clone()),
                "Revert this commit?",
                &format!("Creates a new commit that undoes {}. History isn't rewritten.", &id[..7.min(id.len())]),
                "Revert",
                false,
            ),
            I::OpenCommitOnGitHub(id) => {
                if let Some(slug) = self.slug() {
                    self.open_url(&format!("https://github.com/{slug}/commit/{id}"));
                }
            }
            I::LoadMoreCommits => self.load_history(false),
            I::HistoryFilter(q) => {
                self.st().history_query = q;
                self.push_commits();
            }
            I::Checkout(name, remote) => self.request_checkout(name, remote),
            I::CreateBranch(name) => self.create_branch(name.trim().to_string()),
            I::DeleteBranch(name) => self.confirm(
                Pending::DeleteBranch(name.clone()),
                "Delete branch?",
                &format!(
                    "Deletes the local branch {name}. Git refuses if it has unmerged commits, so no work is lost."
                ),
                "Delete",
                true,
            ),
            I::MergeBranch(name) => {
                let into = self.st().summary.as_ref().map(|s| s.branch.clone()).unwrap_or_default();
                self.confirm(
                    Pending::Merge(name.clone()),
                    "Merge branch?",
                    &format!(
                        "Merge {name} into {into}. If there are conflicts you can resolve them in the Changes tab."
                    ),
                    "Merge",
                    false,
                )
            }
            I::BranchFilter(q) => {
                self.st().branch_query = q;
                self.push_branches();
            }
            I::Fetch => self.fetch(),
            I::Pull => self.pull(),
            I::Push => self.push(),
            I::CancelOp => {
                if let Some(n) = self.cancel.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                    n.notify_one();
                }
            }
            I::ShowClone(url) => self.show_clone(url),
            I::CloneUrlEdited(url) => self.suggest_clone_dest(&url),
            I::BrowseCloneDest => self.browse_folder(true),
            I::BrowseCloneRoot => self.browse_folder(false),
            I::StartClone => self.start_clone(),
            I::GhSignInCli => self.gh_sign_in_cli(),
            I::GhSignInToken(t) => self.gh_sign_in_token(t.trim().to_string()),
            I::GhSignInDevice => self.gh_sign_in_device(),
            I::GhCancelSignIn => {
                if let Some(n) = self.st().device_cancel.take() {
                    n.notify_one();
                }
            }
            I::GhSignOut => self.gh_sign_out(),
            I::GhSwitchAccount(login) => {
                if !login.eq_ignore_ascii_case(&self.st().gh_login) {
                    self.gh_activate(login);
                }
            }
            I::GhAddAccount => self.ui(|st| {
                st.set_gh_error("".into());
                st.set_gh_adding_account(true);
            }),
            I::GhCancelAddAccount => {
                if let Some(n) = self.st().device_cancel.take() {
                    n.notify_one();
                }
                self.ui(|st| st.set_gh_adding_account(false));
            }
            I::GhPinAccount(on) => {
                let (root, login) = {
                    let s = self.st();
                    (s.repo.clone(), s.gh_login.clone())
                };
                if let Some(root) = root {
                    let key = format!("gh_account:{}", root.display());
                    let _ = if on { self.db().set(&key, &login) } else { self.db().remove_setting(&key) };
                }
                self.push_account_pin();
            }
            I::GhRefresh => self.gh_load(true),
            I::GhTab(t) => {
                self.ui(move |st| st.set_gh_tab(t));
                self.st().gh_tab = t;
                self.push_gh_items();
                self.gh_load(false);
            }
            I::GhFilter(q) => {
                self.st().gh_query = q;
                self.push_gh_repos();
                self.push_gh_items();
            }
            I::GhScope(this_repo) => {
                self.ui(move |st| st.set_gh_this_repo(this_repo));
                self.st().gh_this_repo = this_repo;
                self.gh_load(false);
            }
            I::OpenUrl(u) => self.open_url(&u),
            I::OpenInExplorer => {
                if let Some(r) = self.repo() {
                    let _ = open::that_detached(r);
                }
            }
            I::OpenTerminal => self.open_terminal(),
            I::OpenLog => {
                if let Some(p) = crate::log::path() {
                    reveal(p);
                }
            }
            I::OpenFile(p) => self.open_file(&p),
            I::OpenOnGitHub => self.open_on_github(),
            I::CreatePr => self.create_pr(),
            I::PaletteQuery(q) => self.palette_query(&q),
            I::PaletteRun(id) => self.palette_run(&id),
            I::ConfirmAccept => self.confirm_accept(),
            I::SetTheme(m) => {
                let _ = self.db().set("theme", &m.to_string());
                self.ui(move |st| st.set_theme_mode(m));
            }
            I::Tab(t) => {
                // Without a repository only the GitHub tab has anything to show.
                if t != 3 && !self.read(|st| st.has_repo) {
                    return;
                }
                self.ui(move |st| st.set_tab(t));
                self.tab_changed(t);
            }
            I::ShowDialog(name) => self.show_dialog(&name),
            I::CloseDialog => self.ui(|st| st.set_dialog("".into())),
            I::ToggleDiffLine(row, shift) => self.toggle_diff_line(row, shift),
            I::StageHunk(row) => self.stage_hunk(row),
            I::StageSelectedLines => self.stage_selected_lines(),
            I::DiscardSelectedLines => {
                let (key, rows) = self.picked_rows();
                self.confirm_discard_rows(key, rows);
            }
            I::DiscardHunk(row) => {
                let (key, rows) = self.hunk_rows(row);
                self.confirm_discard_rows(key, rows);
            }
            I::ClearLineSelection => self.ui(|st| {
                for r in st.diff.iter_mut() {
                    r.selected = false;
                }
                st.set_diff_selected_count(0);
                st.set_diff_anchor(-1);
            }),
            I::TakeSide(path, mine) => {
                let rebasing = self.st().summary.as_ref().is_some_and(|s| s.state == "Rebasing");
                let whose = match (mine, rebasing) {
                    (true, false) => "your version (the branch you're on)",
                    (true, true) => "your version (the commit being rebased)",
                    (false, false) => "the incoming version",
                    (false, true) => "the version you're rebasing onto",
                };
                self.confirm(
                    Pending::TakeSide { path: path.clone(), mine },
                    if mine { "Use your version?" } else { "Use their version?" },
                    &format!(
                        "{path} becomes {whose} and is marked resolved. Edits you made to it by hand are lost. If that side deleted the file, it's deleted."
                    ),
                    if mine { "Use mine" } else { "Use theirs" },
                    true,
                )
            }
            I::PullWith(mode) => {
                self.ui(|st| st.set_dialog("".into()));
                self.pull_mode(if mode == 2 { ops::PullMode::Rebase } else { ops::PullMode::Merge });
            }
            I::ReviewTrust => {
                let list = self.st().untrusted.clone();
                if list.is_empty() {
                    return;
                }
                let items: String = list.iter().map(|l| format!("\n  • {l}")).collect();
                self.confirm(
                    Pending::Trust,
                    "Trust this repository?",
                    &format!(
                        "Its own Git settings make Git run these programs when you stage, commit, pull or push:{items}\n\nRepositories you cloned yourself rarely have these; ones you were sent as a folder or zip can. Only trust it if you know where it came from. Gitust asks again if the list changes."
                    ),
                    "Trust repository",
                    true,
                )
            }
            I::PanelResized => {
                let (changes, history) = self.read(|st| (st.changes_width, st.history_width));
                let db = self.db();
                let _ = db.set("changes_width", &changes.round().to_string());
                let _ = db.set("history_width", &history.round().to_string());
            }
            I::CheckUpdates => self.check_updates(true),
            I::SetUpdateCheck(on) => {
                let _ = self.db().set("update_check", if on { "1" } else { "0" });
                self.ui(move |st| st.set_update_check(on));
            }
            // history editing (workflow.rs)
            I::AbortOperation => self.abort_operation(),
            I::ContinueOperation => self.continue_operation(),
            I::CherryPick(id) => self.cherry_pick(id),
            I::CreateTag(id) => self.create_tag(id),
            I::UndoCommit => self.undo_commit(),
            I::RenameBranch(name) => self.rename_branch(name),
            I::DeleteTag(name) => self.confirm(
                Pending::DeleteTag(name.clone()),
                "Delete tag?",
                &format!("Deletes the local tag {name}. If it was pushed, it stays on the remote."),
                "Delete tag",
                true,
            ),
            I::PushTag(name) => self.push_tag(name),
            I::ShowStashes => self.load_stashes(true),
            I::StashApply(index) => self.stash_at(index as usize, ops::StashAction::Apply),
            I::StashPopAt(index) => self.stash_at(index as usize, ops::StashAction::Pop),
            I::StashDrop(index) => self.confirm(
                Pending::DropStash(index as usize),
                "Drop this stash?",
                "The stashed changes are deleted for good.",
                "Drop stash",
                true,
            ),
            I::InputAccept => self.input_accept(),
            I::SubmitPr => {
                let (title, body, base, draft) = self
                    .read(|st| (st.pr_title.to_string(), st.pr_body.to_string(), st.pr_base.to_string(), st.pr_draft));
                self.submit_pr(title, body, base, draft)
            }
        }
    }

    pub(super) fn open_on_github(self: &Arc<Self>) {
        let (slug, branch) = {
            let s = self.st();
            (app_slug(&s), s.summary.as_ref().filter(|x| !x.detached && !x.unborn).map(|x| x.branch.clone()))
        };
        if let Some(slug) = slug {
            let url = match branch {
                Some(b) => format!("https://github.com/{slug}/tree/{}", encode_branch(&b)),
                None => format!("https://github.com/{slug}"),
            };
            self.open_url(&url);
        }
    }

    fn slug(&self) -> Option<String> {
        app_slug(&self.st())
    }

    // ───────────────────────── dialogs & navigation ─────────────────────────

    fn show_dialog(self: &Arc<Self>, name: &str) {
        match name {
            "palette" | "switch-branch" => {
                if name == "switch-branch" && self.repo().is_none() {
                    return;
                }
                self.st().palette_mode = if name == "palette" { PaletteMode::All } else { PaletteMode::Branches };
                self.palette_query("");
                self.ui(|st| {
                    st.set_palette_index(0);
                    st.set_dialog("palette".into());
                });
            }
            "new-branch" => {
                if self.repo().is_none() {
                    return;
                }
                self.ui(|st| {
                    st.set_new_branch_name("".into());
                    st.set_dialog("new-branch".into());
                });
            }
            other => {
                let other = other.to_string();
                self.ui(move |st| st.set_dialog(other.into()));
            }
        }
    }

    fn confirm(self: &Arc<Self>, pending: Pending, title: &str, text: &str, button: &str, danger: bool) {
        self.st().pending = Some(pending);
        let (title, text, button) = (title.to_string(), text.to_string(), button.to_string());
        self.ui(move |st| {
            st.set_confirm_title(title.into());
            st.set_confirm_text(text.into());
            st.set_confirm_button(button.into());
            st.set_confirm_danger(danger);
            st.set_dialog("confirm".into());
        });
    }

    fn confirm_accept(self: &Arc<Self>) {
        let pending = self.st().pending.take();
        self.ui(|st| st.set_dialog("".into()));
        match pending {
            Some(Pending::Discard(p)) => self.discard(p),
            Some(Pending::DeleteBranch(b)) => {
                self.simple_op("Deleting branch", vec!["branch", "-d", &b], "Branch deleted")
            }
            Some(Pending::Merge(b)) => self.simple_op("Merging", vec!["merge", "--no-edit", &b], "Merged"),
            Some(Pending::Checkout { name, remote }) => self.checkout(name, remote),
            Some(Pending::Revert(id)) => {
                self.simple_op("Reverting", vec!["revert", "--no-edit", &id], "Commit reverted")
            }
            Some(Pending::Amend) => self.commit(true),
            Some(
                p @ (Pending::Abort(_)
                | Pending::CherryPick(_)
                | Pending::UndoCommit
                | Pending::DeleteTag(_)
                | Pending::DropStash(_)),
            ) => self.workflow_confirmed(p),
            Some(Pending::Trust) => {
                let (root, list) = {
                    let mut s = self.st();
                    (s.repo.clone(), std::mem::take(&mut s.untrusted))
                };
                if let Some(root) = root {
                    let _ = self.db().set(&format!("trust:{}", root.display()), &trust_token(&list));
                }
                self.ui(|st| st.set_untrusted_summary("".into()));
                self.info("Repository trusted");
            }
            Some(Pending::DiscardLines { key, rows }) => self.discard_rows(key, rows),
            Some(Pending::TakeSide { path, mine }) => {
                let rebasing = self.st().summary.as_ref().is_some_and(|s| s.state == "Rebasing");
                self.op("Resolving", true, true, move |_, root, opts| async move {
                    let root = root.ok_or_else(|| anyhow!("No repository"))?;
                    ops::take_side(&root, &path, mine, rebasing, opts).await?;
                    Ok(Some(format!("Resolved {path} with {} version", if mine { "your" } else { "their" })))
                });
            }
            None => {}
        }
    }

    fn tab_changed(self: &Arc<Self>, t: i32) {
        let payload = {
            let mut s = self.st();
            s.tab = t;
            match t {
                0 => Some(s.changes_diff.clone().unwrap_or_default()),
                1 => Some(s.commit_diff.clone().unwrap_or_default()),
                _ => None,
            }
        };
        if let Some(p) = payload {
            self.push_diff(p, false);
        }
        if t == 3 {
            self.gh_load(false);
        }
    }
}

// ───────────────────────────── free helpers ─────────────────────────────

fn app_slug(s: &State) -> Option<String> {
    s.summary.as_ref().and_then(|x| x.github_slug.clone())
}

fn split_path(p: &str) -> (String, String) {
    match p.rsplit_once('/') {
        Some((dir, name)) => (name.to_string(), dir.to_string()),
        None => (p.to_string(), String::new()),
    }
}

// Feature modules: each adds methods to `App`. Declared after the macros above
// so `set_model!` is in scope there.
mod actions;
mod changes;
mod history;
mod hub;
mod intent;
mod palette;
mod remote;
mod repo;
mod workflow;

pub use self::intent::Intent;
#[allow(unused_imports)]
use self::{changes::*, history::*, palette::*, remote::*, repo::*};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_guard() {
        assert!(is_executable_like(Path::new("x/run.BAT")));
        assert!(is_executable_like(Path::new("install.ps1")));
        assert!(!is_executable_like(Path::new("README.md")));
        assert!(!is_executable_like(Path::new("Makefile")));
    }

    #[test]
    fn branch_url_encoding() {
        assert_eq!(encode_branch("feature/a b#1"), "feature/a%20b%231");
    }

    #[test]
    fn palette_ranks_and_filters() {
        let st = State::default();
        let all = build_palette(&st, "");
        assert!(all.iter().any(|i| i.id == "cmd:open"));
        assert!(!all.iter().any(|i| i.id == "cmd:fetch"), "repo commands hidden without a repo");
        let clone = build_palette(&st, "clone");
        assert_eq!(clone[0].id, "cmd:clone");
    }

    #[test]
    fn rows_group_staged_first() {
        let sum = git::Summary {
            staged: vec![FileChange { path: "src/a.rs".into(), old_path: None, status: 'M', staged: true }],
            unstaged: vec![FileChange { path: "b.txt".into(), old_path: None, status: '?', staged: false }],
            ..Default::default()
        };
        let rows = change_rows(&sum);
        assert_eq!(rows.len(), 4);
        assert!(rows[0].header && rows[0].staged);
        assert_eq!(rows[1].name, "a.rs");
        assert_eq!(rows[1].dir, "src");
        assert!(rows[2].header && !rows[2].staged);
    }
}
