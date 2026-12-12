<p align="center"><img src="assets/gitust-512.png" width="96" alt="Gitust logo"></p>

<h1 align="center">Gitust</h1>

<p align="center"><b>A fast, GPU-accelerated, 100% native Git &amp; GitHub desktop client, written in Rust.</b><br>
No Electron, no webview, no Node runtime: one small executable.</p>

<p align="center"><img src="docs/screenshots/changes.png" width="100%" alt="Gitust's Changes view: a syntax-highlighted diff with changed words marked and four lines ticked for staging"></p>

## Why

GitHub Desktop is pleasant but it ships a browser. Gitust keeps the same everyday flow (see what changed, stage, commit, branch, push) in a native, GPU-rendered window built with [GPUI](https://www.gpui.rs) (the framework behind the Zed editor) and [GPUI Component](https://github.com/longbridge/gpui-component), that starts fast and idles at ~0% CPU. GitHub is optional: everything local works offline with no account.

## Gitust vs. GitHub Desktop

> **Test scenario:** both apps open on the same repository (this one) and left idle, on Windows 11 with an AMD Ryzen 7 5700X and 32 GB RAM. Memory and CPU are summed over **all** of each app's processes, measured 20 s after launch over 15 s; median of 3 runs. Reproduce with [`scripts/compare.ps1`](scripts/compare.ps1).

| Metric | GitHub Desktop 3.6.7 (Electron) | Gitust (native Rust + GPUI) | Advantage |
|---|---|---|---|
| **Memory** (private bytes) | 267.3 MB *(across 4 processes)* | **81.6 MB** *(single process)* | ~3.3× less (−69%) |
| **Memory** (working set) | 365.8 MB | **72.4 MB** | ~5× less (−80%) |
| **Size on disk** | 582.4 MB *(app folder)* | **17.1 MB** *(one `.exe`)* | ~34× smaller (−97%) |
| **Window visible after launch** | 561 ms | **283 ms** | ~2× faster |
| **Idle CPU** | 0.05% | 0.02% | both idle |

<p align="center"><img src="assets/benchmark.svg" alt="Bar charts: Gitust uses 3.3 times less private memory, 5 times less working set, is 34 times smaller on disk and shows its window 2 times faster than GitHub Desktop"></p>

Fair print: "window visible" is when the OS reports a window, and an Electron window can appear before its content has loaded, so the real gap to a usable screen is, if anything, larger. The first (cold) launch took 1,319 ms vs 675 ms. GitHub Desktop is a mature product with features Gitust doesn't have yet; this compares what it costs to keep each one open all day.

## Features

**Local Git (works offline, no sign-in)**
- Open any repository (or `gitust <path>` from a terminal), pinned and recent repositories
- Staged / unstaged / untracked / conflicted files, kept live by a debounced, ignore-aware file watcher
- Fast diffs with **syntax highlighting** (20+ languages) and **word-level change highlighting**, line numbers, binary detection, large-file guard (3 MB) and 5,000-line cap
- Conflict view with *ours* / *theirs* regions tinted and marker lines highlighted; **Use mine / Use theirs** per file (rebase-aware, handles a side that deleted the file)
- Stage / unstage per file, **per hunk or per line** (tick lines in the diff, Shift+click for a range), or everything; double-click or Space to stage; discard a file, a hunk or selected lines (always confirmed)
- Commit with summary + description, 72-char hint, **Ctrl+Enter** from anywhere, amend (with a warning if the commit is already pushed)
- History with a **branch graph**, branch/tag decorations, unpushed markers, incremental loading, filter by message/author/SHA, full commit detail and multi-file diff
- Branches: local + remote, ahead/behind, switch (tracks remote branches automatically), create, rename, merge, delete (safe `-d` only)
- Commits: revert, cherry-pick, tag (lightweight or annotated, push one tag), undo the last commit (changes stay staged)
- Merges, rebases, cherry-picks and reverts in progress: **Continue** or **Abort** from the banner
- Stash all (including untracked); list, apply, pop or drop any stash
- Fetch, pull, push / publish branch with live progress and **cancel**; when a pull finds diverged branches you choose merge or rebase
- Clone by URL or `owner/name`, with progress
- Plain-English error explanations (auth, diverged branches, conflicts, rejected pushes, missing identity…), with the raw Git output one click away

**GitHub (optional)**
- Sign in with your existing **GitHub CLI** session, a **personal access token**, or the **OAuth device flow**
- Tokens live in the OS credential vault (Windows Credential Manager / macOS Keychain / Secret Service), never in plain files
- **Several accounts**: switch between them in the GitHub tab, and pin one to a repository so it is picked automatically when you open it (pushes and pulls keep using Git's own credentials)
- Browse your repositories (cached for instant, offline display) and clone or open them in one click
- Open pull requests and issues for the current repository or everything involving you; notifications inbox
- **Create pull requests in the app** (title, description, base, draft); the current branch's open PR and its CI status show in the header

**Workflow**
- Command palette (**Ctrl+P**): fuzzy-search commands, repositories, branches and your GitHub repos
- Menu bar with shortcuts (the system's on macOS, in the window on Windows and Linux), right-click context menus
- Resizable file and commit lists, arrow-key navigation
- Light / dark / follow-system theme; remembers window size, panel widths, last repository and settings
- Opens your terminal or file manager at the repository

## Keyboard

| Action | Shortcut |
|---|---|
| Command palette | Ctrl+P |
| Commit | Ctrl+Enter |
| Fetch · Pull · Push | Ctrl+Shift+F · Ctrl+Shift+L · Ctrl+Shift+P |
| Stage all · Stash | Ctrl+Shift+A · Ctrl+Shift+S |
| New branch · Switch branch | Ctrl+B · Ctrl+Shift+B |
| Changes · History · Branches · GitHub | Ctrl+1 … Ctrl+4 |
| Refresh | F5 |
| Open repository · Clone | Ctrl+O · Ctrl+Shift+N |
| Terminal · File manager | Ctrl+\` · Ctrl+Shift+E |
| Open on GitHub · Create PR | Ctrl+Shift+G · Ctrl+Shift+R |
| Settings | Ctrl+, |

## Performance

Measured with [`scripts/bench.ps1`](scripts/bench.ps1) (release build, small repository, isolated data dir):

| Measure | Plan budget | Small repo | Large repo¹ |
|---|---|---|---|
| Release binary | — | 17.1 MB, single file | |
| Window visible after launch | < 1 s | 291 ms (675 ms first cold run) | |
| Idle private memory | < 120 MB | **82.8 MB** | |
| Idle working set | — | 75 MB | |
| Idle CPU (10 s) | ~0% | 0.01% | |
| Working-tree status | < 500 ms | — | 70 ms (1,001 changed files) |
| First page of history (300) | — | — | 27 ms |

¹ Synthetic: 20,000 files, 5,000 commits, 1,001 modified files. Ryzen 7 5700X, 32 GB RAM, NVMe SSD, Windows 11. Git-layer timings from `GITUST_BENCH_REPO=<path> cargo test --release -- --ignored --nocapture bench_repo`. The window figures were measured with the GPUI build on this repository; the large-repo UI figures from the Slint build no longer apply and haven't been re-measured.

Most of Gitust's memory and startup time is the GPU: GPUI draws every frame with Direct3D 11 and DirectWrite on Windows (Metal on macOS, Vulkan on Linux), and the driver's share of that is fixed, whatever the window shows. Up to version 0.2.1 Gitust used Slint's software renderer, which idled at ~10 MB and showed its window in ~50 ms; GPUI costs more of both but scrolls large diffs and histories smoothly at any window size. The GitHub Desktop figures are from the same machine and method, measured with 0.1.0.

These are measurements on one machine, not promises. Run the script on yours.

How it stays light:
- The UI thread never touches Git, disk or network. Work runs on a 2-thread Tokio runtime plus a blocking pool; results are pushed to the UI as immutable snapshots, and stale results are dropped by sequence number.
- Nothing polls. The watcher ignores `.git` internals except the refs that matter, and skips any path Git ignores (so `cargo build` or `npm install` don't cause refresh storms). Refreshes coalesce.
- Every list is virtualised (only the rows on screen are drawn), and scroll position survives refreshes.
- History walks by time (not topological order) so the first page of a huge repository arrives immediately.
- GitHub data loads only when its tab is visible and is reused for 3 minutes.

## Build

Requirements: Rust 1.88+, a C compiler (MSVC Build Tools on Windows; `cc` elsewhere) for the bundled libgit2 and SQLite, and **Git on PATH** at runtime.

```sh
cargo run --release              # or: cargo run --release -- path/to/repo
cargo test
```

Linux also needs `libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libvulkan1`.

### Enabling “Sign in with your browser” (device flow)

The device-flow button appears only when a GitHub OAuth App client ID is configured:

1. Create an OAuth App at **GitHub → Settings → Developer settings → OAuth Apps** (any homepage URL; callback URL unused).
2. Tick **Enable Device Flow**. No client secret is needed.
3. Build with `GITUST_GITHUB_CLIENT_ID=<client id> cargo build --release`, or set the same variable at runtime.

The other two sign-in methods (GitHub CLI session, personal access token) work without this.

### Release files

`.github/workflows/release.yml` builds them on GitHub Actions: push a tag such as `v0.1.0` to get a **draft** release with everything attached, or run the workflow by hand to get them as build artifacts.

| Platform | Files |
|---|---|
| Windows | `…-windows-x64.msi` (installs to Program Files with a Start-menu shortcut; newer versions upgrade in place) · `…-windows-x64-portable.zip` (unzip and run; the `portable` file keeps settings in a `data` folder next to `gitust.exe`) |
| Linux *(preview)* | `.deb` · `.AppImage` · `.tar.gz` (x86_64, built against glibc 2.28, so Debian 10, Ubuntu 18.10, RHEL 8 or newer) |
| macOS *(preview)* | `.dmg` with a universal `Gitust.app` (Apple Silicon + Intel) |

Linux and macOS builds pass the full test suite in CI, and every push launches the real app on all three systems and checks its window opens (`.github/workflows/smoke.yml`, with screenshots), but they haven't had daily use yet. Nothing is code-signed yet, so Windows SmartScreen warns on first run and macOS needs right-click → Open the first time.

Set the repository variable `GITUST_GITHUB_CLIENT_ID` to build browser sign-in into release builds. Build the Windows zip locally with `cargo build --release` then `./scripts/package.ps1`.

Gitust checks GitHub once a day for a newer release and, if there is one, shows a link in the status bar. It never downloads or installs anything by itself; turn the check off in Settings.

## Architecture

```
GPUI view (src/ui/)  ──── Intent ─────▶  App controller (src/app/)
   ▲  AppState (src/ui/state.rs)              │
   └──── update + wake the window ◀───────────┤
                                              ├─▶ git.rs     libgit2: status, diff, history, branches (read-mostly)
                                              ├─▶ cli.rs     runs the installed git (argv only, no shell)
                                              ├─▶ ops.rs     every repository mutation, tested against real repos
                                              ├─▶ patch.rs   hunk/line staging patches (pure, fuzz-tested)
                                              ├─▶ github.rs  octocrab REST + OS keyring + device flow
                                              ├─▶ store.rs   SQLite: recents, settings, repo-list cache (migrations)
                                              └─▶ watch.rs   debounced, ignore-aware file watcher
```

Design rules:
- **The UI is only a view.** All state and decisions live in the controller; `src/ui/state.rs` is the single contract, and the view sends back `Intent`s (`src/app/intent.rs`).
- **Mutations are serialised** per app through one async lock. Long operations refuse to overlap and can be cancelled; quick ones (stage/unstage) queue.
- **Local reads use libgit2; writes use the Git CLI.** Commits run your hooks and signing config, staging respects LFS and other filters, and network operations reuse your credential manager and SSH agent. Gitust never needs your Git password.
- **No shell strings, ever.** Git is invoked with an explicit argv; paths travel over stdin NUL-separated (`--pathspec-from-file`) with `GIT_LITERAL_PATHSPECS=1`.

## Security notes

- Repositories are treated as untrusted: "Open file" reveals executables and scripts in the file manager instead of running them, and only `http(s)` links are opened.
- Gitust never force-pushes, never hard-resets, and deletes branches only with `git branch -d` (refuses unmerged work). Discarding changes, merging, reverting and amending a pushed commit all ask first.
- `GIT_TERMINAL_PROMPT=0` prevents hidden prompts; GUI credential managers still work.
- A repository's own `.git/config` and hooks can make Git run programs (`core.fsmonitor`, `core.sshCommand`, filter and diff drivers, `core.hooksPath`, hook scripts…), which matters for a repository you were sent as a zip. Gitust reads repositories with libgit2, which runs none of them, and won't run any Git command in a repository with such settings until you review the list and trust it. Trust is remembered per repository and asked again if the list changes.
- Line staging applies a patch built from the exact diff you saw: if the file changed in between, nothing is staged. The patch goes through `git apply --cached` with `apply.whitespace` and `apply.ignoreWhitespace` overridden, so the lines are staged byte for byte. Randomized tests compare the resulting index against an independent model.
- Signing out deletes the token from the vault and clears cached GitHub data. Only repository metadata is cached; issue and PR contents are not stored.

## Data & configuration

| What | Where |
|---|---|
| Settings, recents, GitHub repo cache | `%APPDATA%\Gitust\gitust.db` · `~/Library/Application Support/Gitust` · `~/.local/share/Gitust` |
| GitHub token | OS credential vault, service `gitust` |
| Log file (errors and crashes; no tokens or file contents) | `gitust.log` in the data folder, rolled over at 1 MB · **Help → Show log file** |
| Portable mode | a file named `portable` next to `gitust.exe` → data in `data\` beside it |
| `GITUST_DATA_DIR` | Override the data folder (tests, scripts) |
| `GITUST_GITHUB_CLIENT_ID` | OAuth App client ID for device-flow sign-in |

## Known limitations / next steps

- Line staging is off for renames, binary files, symlinks/submodules and files with `filter`, `working-tree-encoding` or `ident` attributes (stage those as whole files)
- GitHub.com only (no Enterprise host setting)
- Opens your system terminal rather than embedding one
- No built-in merge editor: conflicts can be resolved by taking one side whole, otherwise in your editor
- Needs a GPU driver with Direct3D 11 (Windows), Metal (macOS) or Vulkan (Linux); virtual machines without graphics acceleration may not open the window
- Developed and tested on Windows 11. Linux and macOS builds pass the tests and a launch test in CI and ship with each release, but haven't had daily use yet
- Releases aren't code-signed yet; updates are announced, not installed automatically

## License

Gitust is licensed under either of

- [MIT license](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option. Unless you explicitly state otherwise, any contribution you submit for inclusion in Gitust is dual licensed as above, without any additional terms or conditions.

The UI is built with [GPUI](https://www.gpui.rs) and [GPUI Component](https://github.com/longbridge/gpui-component) (both Apache-2.0). Icons are from [Lucide](https://lucide.dev) (ISC, see [`assets/icons/LICENSE-LUCIDE`](assets/icons/LICENSE-LUCIDE)).

The logo source is [`assets/logo.svg`](assets/logo.svg) (plus [`assets/logo-small.svg`](assets/logo-small.svg) for 16–24 px icons); `cargo run --example render_icons` regenerates the PNG and `.ico`.
