// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cli;
mod git;
mod github;
mod graph;
mod highlight;
#[cfg(target_os = "linux")]
mod linux;
mod log;
mod ops;
mod patch;
mod store;
mod util;
mod watch;

mod ui;

use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let started = Instant::now();
    log::init(&store::data_dir());
    log::info(&format!(
        "Gitust {} starting on {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    ));

    // The AppImage's library fallbacks ran before main (see linux.rs).
    #[cfg(target_os = "linux")]
    linux::log_startup_notes();

    // Two workers are plenty: git2 work runs on the blocking pool, network is async.
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(8)
        .thread_name("gitust-worker")
        .enable_all()
        .build()?;

    let store = store::Store::open_default().or_else(|e| {
        log::error(&format!("settings database unavailable ({e:#}); using an in-memory store"));
        store::Store::in_memory()
    })?;

    let view = ui::state::UiHandle::new();
    let app = app::App::new(view.clone(), rt.handle().clone(), store);
    // `gitust [path]` opens a repository directly, like `code .`.
    let initial =
        std::env::args_os().nth(1).map(std::path::PathBuf::from).map(|p| std::path::absolute(&p).unwrap_or(p));
    ui::run(app, view, initial, started);

    rt.shutdown_timeout(std::time::Duration::from_millis(500));
    Ok(())
}
