//! Overlay design tokens (dark + light) and OS light/dark detection.

use crate::config::{self, Config};
use crate::uifb::C4;

/// `0xRRGGBB` at `pct10` tenths of a percent opacity (960 = 96 %).
pub const fn rgba(hex: u32, pct10: u32) -> C4 {
    C4::new(
        (hex >> 16) as u8,
        (hex >> 8) as u8,
        hex as u8,
        ((pct10 * 255 + 500) / 1000) as u8,
    )
}

const fn rgb(hex: u32) -> C4 {
    rgba(hex, 1000)
}

/// Shadow layers as (y offset, spread) in logical px; index 0 is the contact
/// shadow, 3 the ambient one. Draw 3 → 0.
pub const SHADOW: [(f32, f32); 4] = [(1.0, 0.0), (3.0, 2.0), (7.0, 5.0), (12.0, 9.0)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub surface: C4,
    pub border: C4,
    pub separator: C4,
    pub icon: C4,
    pub icon_hover: C4,
    pub bg_hover: C4,
    pub bg_pressed: C4,
    /// Recessed fill of input fields (text field, dropdown, shortcut box).
    pub field_bg: C4,
    pub text: C4,
    pub text_muted: C4,
    pub accent: C4,
    pub accent_bg: C4,
    pub accent_bg_hover: C4,
    pub accent_ring: C4,
    pub accent_fg: C4,
    pub tooltip_bg: C4,
    pub tooltip_text: C4,
    pub key_bg: C4,
    pub key_text: C4,
    pub danger_bg: C4,
    pub danger_fg: C4,
    pub success: C4,
    pub error: C4,
    pub dim: C4,
    pub rim: C4,
    pub sel_outer: C4,
    pub sel_inner: C4,
    pub handle_halo: C4,
    pub shadow: [C4; 4],
}

pub const DARK: Theme = Theme {
    dark: true,
    surface: rgba(0x1B1C20, 960),
    border: rgba(0xFFFFFF, 90),
    separator: rgba(0xFFFFFF, 100),
    icon: rgb(0xA3A7B3),
    icon_hover: rgb(0xECEEF3),
    bg_hover: rgba(0xFFFFFF, 60),
    bg_pressed: rgba(0xFFFFFF, 110),
    field_bg: rgba(0x000000, 220),
    text: rgb(0xECEEF3),
    text_muted: rgb(0x9296A3),
    accent: rgb(0x8B93FF),
    accent_bg: rgba(0x8B93FF, 180),
    accent_bg_hover: rgba(0x8B93FF, 240),
    accent_ring: rgba(0x8B93FF, 300),
    accent_fg: rgb(0xB7BCFF),
    tooltip_bg: rgba(0x0E0F12, 970),
    tooltip_text: rgb(0xF2F3F6),
    key_bg: rgba(0xFFFFFF, 140),
    key_text: rgb(0xC4C7D0),
    danger_bg: rgba(0xFF6B6B, 160),
    danger_fg: rgb(0xFF8F8F),
    success: rgb(0x4ADE9A),
    error: rgb(0xFF7A7A),
    dim: rgba(0x07080B, 580),
    rim: rgba(0xFFFFFF, 220),
    sel_outer: rgba(0x000000, 400),
    sel_inner: rgba(0x000000, 280),
    handle_halo: rgba(0x000000, 450),
    shadow: [
        rgba(0x000000, 260),
        rgba(0x000000, 150),
        rgba(0x000000, 80),
        rgba(0x000000, 40),
    ],
};

pub const LIGHT: Theme = Theme {
    dark: false,
    surface: rgba(0xFAFAFC, 970),
    border: rgba(0x000000, 80),
    separator: rgba(0x000000, 100),
    icon: rgb(0x5F6473),
    icon_hover: rgb(0x15171E),
    bg_hover: rgba(0x000000, 60),
    bg_pressed: rgba(0x000000, 100),
    field_bg: rgb(0xFFFFFF),
    text: rgb(0x15171E),
    text_muted: rgb(0x737889),
    accent: rgb(0x5B63F5),
    accent_bg: rgba(0x5B63F5, 120),
    accent_bg_hover: rgba(0x5B63F5, 180),
    accent_ring: rgba(0x5B63F5, 320),
    accent_fg: rgb(0x4047D6),
    tooltip_bg: rgba(0x16171C, 970),
    tooltip_text: rgb(0xF2F3F6),
    key_bg: rgba(0xFFFFFF, 140),
    key_text: rgb(0xC4C7D0),
    danger_bg: rgba(0xDC2626, 100),
    danger_fg: rgb(0xC62828),
    success: rgb(0x1E9E63),
    error: rgb(0xD64545),
    dim: rgba(0x07080B, 460),
    rim: rgba(0x000000, 180),
    sel_outer: rgba(0xFFFFFF, 550),
    sel_inner: rgba(0xFFFFFF, 350),
    handle_halo: rgba(0x000000, 450),
    shadow: [
        rgba(0x000000, 140),
        rgba(0x000000, 90),
        rgba(0x000000, 50),
        rgba(0x000000, 25),
    ],
};

impl Theme {
    /// Replace the accent and re-derive its tints (spec: 18/24/30 % dark,
    /// 12/18/32 % light).
    pub fn with_accent(mut self, c: C4) -> Self {
        let (bg, hover, ring) = if self.dark { (180, 240, 300) } else { (120, 180, 320) };
        let tint = |pct10: u32| C4 {
            a: ((pct10 * 255 + 500) / 1000) as u8,
            ..c
        };
        self.accent = c;
        self.accent_bg = tint(bg);
        self.accent_bg_hover = tint(hover);
        self.accent_ring = tint(ring);
        self.accent_fg = c;
        self
    }

    /// Dim opacity for the configured `contrast_opacity` (default 148 = 58 %);
    /// the light theme dims 46/58 as much so the light bar still floats.
    pub fn dim_alpha(&self, cfg_opacity: u8) -> u8 {
        if self.dark {
            cfg_opacity
        } else {
            (cfg_opacity as u32 * 46 / 58) as u8
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Tests: how often this thread called [`resolve`].
    pub static RESOLVED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Theme for this capture: config `theme` first, then the OS setting.
pub fn resolve(cfg: &Config) -> Theme {
    #[cfg(test)]
    RESOLVED.with(|n| n.set(n.get() + 1));
    resolve_with(cfg, os_prefers_dark)
}

pub fn resolve_with(cfg: &Config, probe: impl FnOnce() -> Option<bool>) -> Theme {
    let dark = match cfg.theme.trim().to_ascii_lowercase().as_str() {
        "dark" => true,
        "light" => false,
        _ => probe().unwrap_or(true),
    };
    let base = if dark { DARK } else { LIGHT };
    match config::parse_color(&cfg.ui_color) {
        Some((r, g, b, _)) => {
            let c = C4::rgb(r, g, b);
            // The Settings swatches have their own light-theme shade.
            let c = match ACCENTS.iter().find(|a| a.1 == c) {
                Some(a) if !dark => a.2,
                _ => c,
            };
            base.with_accent(c)
        }
        None => base,
    }
}

/// The accent swatches of Settings → General: (name, `ui_color` / dark
/// shade, light-theme shade). Periwinkle is the theme's own (`ui_color`
/// empty).
pub const ACCENTS: [(&str, C4, C4); 2] = [("Teal", rgb(0x5CC8C2), rgb(0x16897F)), ("Amber", rgb(0xF2A65A), rgb(0xB8661A))]; // (the names are ids)

#[cfg(windows)]
fn os_prefers_dark() -> Option<bool> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut val: u32 = 1;
    let mut len = std::mem::size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut val).cast()),
            Some(&raw mut len),
        )
    };
    rc.is_ok().then_some(val == 0)
}

#[cfg(target_os = "macos")]
fn os_prefers_dark() -> Option<bool> {
    use crate::wind::{msg0, msg1, ns_string, objc_cls, objc_sel};
    use std::ffi::{CStr, c_char, c_void};
    // NSUserDefaults (not the `defaults` tool) so this works in the App Sandbox.
    unsafe {
        let defaults: *mut c_void =
            msg0(objc_cls(c"NSUserDefaults"), objc_sel(c"standardUserDefaults"));
        if defaults.is_null() {
            return None;
        }
        let v: *mut c_void = msg1(
            defaults,
            objc_sel(c"stringForKey:"),
            ns_string("AppleInterfaceStyle"),
        );
        if v.is_null() {
            return Some(false); // key absent = light mode
        }
        let p: *const c_char = msg0(v, objc_sel(c"UTF8String"));
        if p.is_null() {
            return Some(false);
        }
        Some(parse_macos_style(true, &CStr::from_ptr(p).to_string_lossy()))
    }
}

#[cfg(target_os = "linux")]
fn os_prefers_dark() -> Option<bool> {
    static OS: Asked = Asked::new();
    OS.get(FRESH, WAIT, || {
        let out = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "color-scheme"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        parse_gsettings(&String::from_utf8_lossy(&out.stdout))
    })
}

/// How long the desktop's answer is used before it is asked again.
#[cfg(target_os = "linux")]
const FRESH: std::time::Duration = std::time::Duration::from_secs(2);
/// The longest the desktop is waited for; a later answer is used next time.
#[cfg(target_os = "linux")]
const WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// The last answer to a question that starts a program (`gsettings`: slow
/// on a busy machine, and stuck when the settings service is). Windows ask
/// on their event loop, so it runs on a thread of its own, one at a time.
#[cfg(target_os = "linux")]
struct Asked {
    state: std::sync::Mutex<AskedState>,
    done: std::sync::Condvar,
}

#[cfg(target_os = "linux")]
struct AskedState {
    /// The last answer and when it came.
    last: Option<(std::time::Instant, Option<bool>)>,
    /// When the question being answered now was asked.
    asking: Option<std::time::Instant>,
}

#[cfg(target_os = "linux")]
impl Asked {
    const fn new() -> Asked {
        Asked { state: std::sync::Mutex::new(AskedState { last: None, asking: None }), done: std::sync::Condvar::new() }
    }

    /// The answer, at most `fresh` old, or the one before it (`None` at
    /// first) when `ask` takes longer than `wait`. The wait counts from
    /// when the question was asked: a stuck one delays its callers once.
    fn get(&'static self, fresh: std::time::Duration, wait: std::time::Duration, ask: impl FnOnce() -> Option<bool> + Send + 'static) -> Option<bool> {
        let lock = || self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = lock();
        if let Some((at, v)) = st.last
            && at.elapsed() < fresh
        {
            return v;
        }
        let since = *st.asking.get_or_insert_with(|| {
            let run = move || {
                let v = ask();
                let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                st.last = Some((std::time::Instant::now(), v));
                st.asking = None;
                self.done.notify_all();
            };
            if let Err(e) = std::thread::Builder::new().name("rustshot-theme".into()).spawn(run) {
                eprintln!("rustshot: cannot ask for the desktop's theme: {e}");
            }
            std::time::Instant::now()
        });
        while st.asking.is_some() {
            let left = wait.saturating_sub(since.elapsed());
            if left.is_zero() {
                break;
            }
            st = self.done.wait_timeout(st, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        st.last.and_then(|(_, v)| v)
    }
}

/// `AppleInterfaceStyle` is "Dark" in dark mode and absent in light mode.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_macos_style(present: bool, value: &str) -> bool {
    present && value.trim() == "Dark"
}

/// `gsettings get org.gnome.desktop.interface color-scheme` output.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_gsettings(stdout: &str) -> Option<bool> {
    match stdout.trim().trim_matches('\'') {
        "prefer-dark" => Some(true),
        "default" | "prefer-light" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::uifb::C4;

    fn cfg(theme: &str, ui: &str) -> Config {
        Config {
            theme: theme.into(),
            ui_color: ui.into(),
            ..Config::default()
        }
    }

    #[test]
    fn percent_alpha_rounds() {
        assert_eq!(rgba(0x1B1C20, 960).a, 245);
        assert_eq!(rgba(0, 25).a, 6);
        assert_eq!(rgba(0xABCDEF, 1000), C4::rgb(0xAB, 0xCD, 0xEF));
    }

    #[test]
    fn explicit_mode_beats_os() {
        assert!(!resolve_with(&cfg("light", ""), || Some(true)).dark);
        assert!(resolve_with(&cfg("dark", ""), || Some(false)).dark);
    }

    #[test]
    fn auto_follows_os_and_defaults_dark() {
        assert!(!resolve_with(&cfg("auto", ""), || Some(false)).dark);
        assert!(resolve_with(&cfg("auto", ""), || None).dark);
        assert!(resolve_with(&cfg("bogus", ""), || None).dark);
    }

    #[test]
    fn default_accent_is_periwinkle() {
        assert_eq!(resolve_with(&cfg("dark", ""), || None).accent, C4::rgb(0x8B, 0x93, 0xFF));
        assert_eq!(resolve_with(&cfg("light", ""), || None).accent, C4::rgb(0x5B, 0x63, 0xF5));
    }

    #[test]
    fn accent_swatches_have_a_light_shade() {
        let teal = Config { ui_color: "#5cc8c2".into(), theme: "dark".into(), ..Config::default() };
        assert_eq!(resolve(&teal).accent, C4::rgb(0x5C, 0xC8, 0xC2));
        let light = Config { theme: "light".into(), ..teal.clone() };
        assert_eq!(resolve(&light).accent, C4::rgb(0x16, 0x89, 0x7F));
        let other = Config { ui_color: "#123456".into(), theme: "light".into(), ..Config::default() };
        assert_eq!(resolve(&other).accent, C4::rgb(0x12, 0x34, 0x56), "a custom color is used as is");
    }

    #[test]
    fn ui_color_overrides_accent_and_tints() {
        let t = resolve_with(&cfg("dark", "#00ff00"), || None);
        assert_eq!(t.accent, C4::rgb(0, 255, 0));
        assert_eq!(t.accent_fg, C4::rgb(0, 255, 0));
        assert_eq!(t.accent_bg, C4::new(0, 255, 0, 46));
        assert_eq!(t.accent_ring, C4::new(0, 255, 0, 77));
    }

    #[test]
    fn light_dim_is_lighter() {
        assert_eq!(DARK.dim_alpha(148), 148);
        assert_eq!(LIGHT.dim_alpha(148), 117);
    }

    #[test]
    fn os_output_parsing() {
        assert_eq!(parse_gsettings("'prefer-dark'\n"), Some(true));
        assert_eq!(parse_gsettings("'default'"), Some(false));
        assert_eq!(parse_gsettings("weird"), None);
        assert!(parse_macos_style(true, "Dark"));
        assert!(!parse_macos_style(false, ""));
    }

    /// The desktop is asked once for many callers, again once the answer is
    /// old, and a stuck question holds nobody up for long.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_desktop_is_asked_off_thread_and_seldom() {
        use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
        use std::time::{Duration, Instant};
        const LONG: Duration = Duration::from_secs(60);
        static A: Asked = Asked::new();
        static N: AtomicU32 = AtomicU32::new(0);
        for _ in 0..100 {
            let v = A.get(LONG, LONG, || {
                N.fetch_add(1, SeqCst);
                Some(true)
            });
            assert_eq!(v, Some(true));
        }
        assert_eq!(N.load(SeqCst), 1);
        assert_eq!(A.get(Duration::ZERO, LONG, || Some(false)), Some(false), "an old answer is asked again");

        // Stuck until `free` goes: the last answer meanwhile.
        let (free, stuck) = std::sync::mpsc::channel::<()>();
        let wait = Duration::from_millis(50);
        let t0 = Instant::now();
        let v = A.get(Duration::ZERO, wait, move || {
            let _ = stuck.recv();
            Some(true)
        });
        assert_eq!(v, Some(false));
        assert!(t0.elapsed() >= wait);
        for _ in 0..1000 {
            assert_eq!(A.get(Duration::ZERO, wait, || unreachable!("one at a time")), Some(false));
        }
        assert!(t0.elapsed() < Duration::from_secs(20), "each call waited: {:?}", t0.elapsed());
        drop(free);
        // Its answer is taken once it comes.
        while A.get(LONG, LONG, || Some(true)) != Some(true) {
            assert!(t0.elapsed() < Duration::from_secs(20));
        }
    }
}
