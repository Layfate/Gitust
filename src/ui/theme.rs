//! Design tokens: Primer-inspired neutrals with a Rust-orange brand accent.
//! The same palette also restyles GPUI Component's controls, so its buttons,
//! inputs and menus match the hand-drawn parts of the window.

use gpui::{App, Global, Hsla, Rgba, SharedString, Window, px, rgba};
use gpui_component::{Theme, ThemeMode};

/// `0xRRGGBBAA`.
fn c(v: u32) -> Hsla {
    Hsla::from(rgba(v))
}

#[derive(Clone)]
pub struct Palette {
    pub bg: Hsla,
    pub surface: Hsla,
    pub surface_2: Hsla,
    pub raised: Hsla,
    pub hover: Hsla,
    pub pressed: Hsla,
    pub selected: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub subtle: Hsla,
    pub accent: Hsla,
    pub accent_fg: Hsla,
    pub brand: Hsla,
    pub green: Hsla,
    pub red: Hsla,
    pub yellow: Hsla,
    pub purple: Hsla,
    pub pink: Hsla,
    pub add_bg: Hsla,
    pub add_gutter: Hsla,
    pub del_bg: Hsla,
    pub del_gutter: Hsla,
    pub hunk_bg: Hsla,
    pub ours_bg: Hsla,
    pub theirs_bg: Hsla,
    /// Changed words inside an added/removed line.
    pub add_emph: Hsla,
    pub del_emph: Hsla,
    pub syn_keyword: Hsla,
    pub syn_type: Hsla,
    pub syn_string: Hsla,
    pub syn_number: Hsla,
    pub syn_comment: Hsla,
    pub syn_attr: Hsla,
    pub syn_func: Hsla,
    pub scrim: Hsla,
    pub mono: SharedString,
}

impl Global for Palette {}

impl Palette {
    pub fn new(dark: bool) -> Self {
        let p = |d: u32, l: u32| c(if dark { d } else { l });
        Self {
            bg: p(0x0d1117ff, 0xffffffff),
            surface: p(0x151b23ff, 0xf6f8faff),
            surface_2: p(0x1d242dff, 0xeef1f4ff),
            raised: p(0x212830ff, 0xffffffff),
            hover: p(0xb1bac41a, 0x8189961a),
            pressed: p(0xb1bac42e, 0x8189962e),
            selected: p(0x388bfd26, 0x0969da17),
            border: p(0x2f363eff, 0xd1d9e0ff),
            border_strong: p(0x3d444dff, 0xc1c9d1ff),
            fg: p(0xe6edf3ff, 0x1f2328ff),
            muted: p(0x9198a1ff, 0x59636eff),
            subtle: p(0x6e7681ff, 0x818b98ff),
            accent: p(0x4493f8ff, 0x0969daff),
            accent_fg: c(0xffffffff),
            brand: p(0xff8a3dff, 0xd9480fff),
            green: p(0x3fb950ff, 0x1a7f37ff),
            red: p(0xf85149ff, 0xd1242fff),
            yellow: p(0xd29922ff, 0x9a6700ff),
            purple: p(0xab7df8ff, 0x8250dfff),
            pink: p(0xf778baff, 0xbf3989ff),
            add_bg: p(0x2ea04326, 0xdafbe1ff),
            add_gutter: p(0x3fb9504d, 0xaceebbff),
            del_bg: p(0xf8514926, 0xffebe9ff),
            del_gutter: p(0xf851494d, 0xffcecbff),
            hunk_bg: p(0x388bfd1a, 0xddf4ffff),
            ours_bg: p(0x388bfd26, 0xddf4ffff),
            theirs_bg: p(0xab7df826, 0xfbefffff),
            add_emph: p(0x2ea04366, 0xabf2bcff),
            del_emph: p(0xf8514966, 0xffb8b0ff),
            syn_keyword: p(0xff7b72ff, 0xcf222eff),
            syn_type: p(0xffa657ff, 0x953800ff),
            syn_string: p(0xa5d6ffff, 0x0a3069ff),
            syn_number: p(0x79c0ffff, 0x0550aeff),
            syn_comment: p(0x8b949eff, 0x6e7781ff),
            syn_attr: p(0x79c0ffff, 0x0550aeff),
            syn_func: p(0xd2a8ffff, 0x8250dfff),
            scrim: p(0x010409b3, 0x1f232866),
            mono: mono_font().into(),
        }
    }

    /// History graph lanes (cycled; lane identity matters less than continuity).
    pub fn lane(&self, i: i32) -> Hsla {
        match i.rem_euclid(6) {
            0 => self.brand,
            1 => self.accent,
            2 => self.purple,
            3 => self.green,
            4 => self.yellow,
            _ => self.pink,
        }
    }

    pub fn syntax(&self, tok: i32) -> Hsla {
        match tok {
            1 => self.syn_keyword,
            2 => self.syn_type,
            3 => self.syn_string,
            4 => self.syn_number,
            5 => self.syn_comment,
            6 => self.syn_attr,
            7 => self.syn_func,
            _ => self.fg,
        }
    }

    pub fn status(&self, s: &str) -> Hsla {
        match s {
            "A" | "?" => self.green,
            "D" | "U" => self.red,
            "R" | "T" => self.purple,
            _ => self.yellow,
        }
    }

    /// The colour of a GitHub item's state ("open", "merged"…).
    pub fn gh_state(&self, s: &str) -> Hsla {
        match s {
            "open" => self.green,
            "merged" => self.purple,
            "closed" => self.red,
            _ => self.muted,
        }
    }
}

pub fn mono_font() -> &'static str {
    if cfg!(windows) {
        "Consolas"
    } else if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "DejaVu Sans Mono"
    }
}

/// The palette for the window, from the user's choice (0 system, 1 light, 2 dark).
pub fn palette(cx: &App) -> &Palette {
    cx.global::<Palette>()
}

/// Applies `mode` to both the Gitust palette and GPUI Component's theme.
pub fn apply(mode: i32, window: Option<&mut Window>, cx: &mut App) {
    let system_dark = match &window {
        Some(w) => matches!(w.appearance(), gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark),
        None => matches!(cx.window_appearance(), gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark),
    };
    let dark = mode == 2 || (mode == 0 && system_dark);
    let p = Palette::new(dark);
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    Theme::update(cx, |t| {
        t.font_size = px(13.);
        t.mono_font_family = p.mono.clone();
        // No system fonts: the AppImage's DejaVu Sans is the only one there is.
        #[cfg(target_os = "linux")]
        if std::env::var_os(crate::linux::FALLBACK_FONTS).is_some() {
            t.font_family = "DejaVu Sans".into();
        }
        t.mono_font_size = px(12.);
        t.radius = px(6.);
        t.radius_lg = px(8.);
        t.shadow = true;
        let k = &mut t.colors;
        k.background = p.bg;
        k.foreground = p.fg;
        k.border = p.border;
        k.input = p.border_strong;
        k.ring = p.accent;
        k.caret = p.fg;
        k.selection = p.accent.opacity(0.35);
        k.muted = p.surface_2;
        k.muted_foreground = p.muted;
        k.accent = p.hover;
        k.accent_foreground = p.fg;
        k.popover = p.raised;
        k.popover_foreground = p.fg;
        k.primary = p.accent;
        k.primary_hover = p.accent.opacity(0.88);
        k.primary_active = p.accent.opacity(0.76);
        k.primary_foreground = p.accent_fg;
        k.secondary = p.surface_2;
        k.secondary_hover = blend(p.surface_2, p.hover);
        k.secondary_active = blend(p.surface_2, p.pressed);
        k.secondary_foreground = p.fg;
        k.danger = p.red;
        k.danger_hover = p.red.opacity(0.88);
        k.danger_active = p.red.opacity(0.76);
        k.danger_foreground = p.accent_fg;
        k.success = p.green;
        k.success_foreground = p.accent_fg;
        k.warning = p.yellow;
        k.info = p.accent;
        k.list = p.bg;
        k.list_even = p.bg;
        k.list_head = p.surface;
        k.list_hover = p.hover;
        k.list_active = p.selected;
        k.list_active_border = p.accent;
        k.sidebar = p.surface;
        k.sidebar_foreground = p.fg;
        k.sidebar_border = p.border;
        k.scrollbar = gpui::transparent_black();
        k.scrollbar_thumb = p.subtle.opacity(0.45);
        k.scrollbar_thumb_hover = p.subtle.opacity(0.7);
        k.progress_bar = p.accent;
        k.switch = p.border_strong;
        k.tab = p.bg;
        k.link = p.accent;
        k.link_hover = p.accent;
        k.link_active = p.accent;
        k.button = p.surface_2;
        k.button_hover = blend(p.surface_2, p.hover);
        k.button_active = blend(p.surface_2, p.pressed);
        k.button_foreground = p.fg;
        k.button_primary = p.accent;
        k.button_primary_hover = p.accent.opacity(0.88);
        k.button_primary_active = p.accent.opacity(0.76);
        k.button_primary_foreground = p.accent_fg;
        k.button_danger = p.red;
        k.button_danger_hover = p.red.opacity(0.88);
        k.button_danger_active = p.red.opacity(0.76);
        k.button_danger_foreground = p.accent_fg;
    });
    cx.set_global(p);
    cx.refresh_windows();
}

/// `over` drawn on top of `base` (for translucent hover tints on a solid fill).
fn blend(base: Hsla, over: Hsla) -> Hsla {
    let (b, o) = (Rgba::from(base), Rgba::from(over));
    let a = o.a;
    Hsla::from(Rgba {
        r: b.r * (1.0 - a) + o.r * a,
        g: b.g * (1.0 - a) + o.g * a,
        b: b.b * (1.0 - a) + o.b * a,
        a: b.a,
    })
}
