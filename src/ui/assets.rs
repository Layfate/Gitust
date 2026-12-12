//! SVGs compiled into the binary: Gitust's logo and the Lucide icons it uses
//! (ISC licensed, see assets/icons/LICENSE-LUCIDE). Anything else, such as
//! GPUI Component's own control icons, comes from its bundled set.

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

macro_rules! embedded {
    ($($name:literal),* $(,)?) => {
        &[$(
            (concat!("icons/", $name, ".svg"), include_bytes!(concat!("../../assets/icons/", $name, ".svg")) as &[u8]),
        )*]
    };
}

const FILES: &[(&str, &[u8])] = embedded![
    "archive",
    "arrow-down-to-line",
    "arrow-up-from-line",
    "bell",
    "book-marked",
    "check",
    "chevron-down",
    "circle-dot",
    "circle-user",
    "clock",
    "cloud",
    "command",
    "download",
    "external-link",
    "file-diff",
    "folder-open",
    "git-branch",
    "git-commit-horizontal",
    "git-merge",
    "git-pull-request",
    "lock",
    "minus",
    "pin",
    "plus",
    "refresh-cw",
    "settings",
    "tag",
    "terminal",
    "undo-2",
    "user",
    "x",
];

pub const LOGO: &str = "gitust/logo.svg";
const LOGO_SVG: &[u8] = include_bytes!("../../assets/logo.svg");

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(LOGO_SVG)));
        }
        if let Some((_, data)) = FILES.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(data)));
        }
        gpui_kit_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out: Vec<SharedString> =
            FILES.iter().filter(|(p, _)| p.starts_with(path)).map(|(p, _)| SharedString::from(*p)).collect();
        out.extend(gpui_kit_assets::Assets.list(path)?);
        out.sort();
        out.dedup();
        Ok(out)
    }
}

/// Gitust's icons by role, so views don't spell file names.
#[derive(Clone, Copy)]
pub enum Ic {
    Bell,
    Branch,
    Changes,
    Check,
    Chevron,
    Clock,
    Close,
    Cloud,
    Command,
    Commit,
    Download,
    External,
    Fetch,
    Folder,
    Issue,
    Lock,
    Merge,
    Minus,
    Pin,
    Plus,
    Pr,
    Pull,
    Push,
    Repo,
    Settings,
    Stash,
    Tag,
    Terminal,
    Undo,
    User,
}

impl Ic {
    pub fn path(self) -> &'static str {
        match self {
            Ic::Bell => "icons/bell.svg",
            Ic::Branch => "icons/git-branch.svg",
            Ic::Changes => "icons/file-diff.svg",
            Ic::Check => "icons/check.svg",
            Ic::Chevron => "icons/chevron-down.svg",
            Ic::Clock => "icons/clock.svg",
            Ic::Close => "icons/x.svg",
            Ic::Cloud => "icons/cloud.svg",
            Ic::Command => "icons/command.svg",
            Ic::Commit => "icons/git-commit-horizontal.svg",
            Ic::Download => "icons/download.svg",
            Ic::External => "icons/external-link.svg",
            Ic::Fetch => "icons/refresh-cw.svg",
            Ic::Folder => "icons/folder-open.svg",
            Ic::Issue => "icons/circle-dot.svg",
            Ic::Lock => "icons/lock.svg",
            Ic::Merge => "icons/git-merge.svg",
            Ic::Minus => "icons/minus.svg",
            Ic::Pin => "icons/pin.svg",
            Ic::Plus => "icons/plus.svg",
            Ic::Pr => "icons/git-pull-request.svg",
            Ic::Pull => "icons/arrow-down-to-line.svg",
            Ic::Push => "icons/arrow-up-from-line.svg",
            Ic::Repo => "icons/book-marked.svg",
            Ic::Settings => "icons/settings.svg",
            Ic::Stash => "icons/archive.svg",
            Ic::Tag => "icons/tag.svg",
            Ic::Terminal => "icons/terminal.svg",
            Ic::Undo => "icons/undo-2.svg",
            Ic::User => "icons/circle-user.svg",
        }
    }
}

impl From<Ic> for gpui_component::Icon {
    fn from(i: Ic) -> Self {
        gpui_component::Icon::empty().path(i.path())
    }
}
