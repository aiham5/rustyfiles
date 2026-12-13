//! Clean no-op / data-only Linux stubs for Windows-specific shell, registry, COM, and Explorer modules.
#![allow(dead_code, unused_variables)]

pub mod activate {
    use std::time::Duration;
    pub const ACTIVATION_WAIT: Duration = Duration::from_millis(600);
    pub fn packaged(_aumid: &str, _args: &str) -> anyhow::Result<()> { Ok(()) }
}

pub mod app_icon {
    use std::path::PathBuf;
    pub fn candidates() -> Vec<PathBuf> { Vec::new() }
    pub fn apply(_wanted: Option<&str>) -> usize { 0 }
}

pub mod apps_direct {}

pub mod appvolume {
    pub fn wheel_lines() -> u32 { 3 }
    pub fn notches_of_lines(lines: f32, lines_per_notch: u32) -> f32 {
        lines / lines_per_notch.max(1) as f32
    }
}

pub mod bench {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub enum AppKind {
        Rustyfiles,
        Explorer,
        Files,
        FilePilot,
        Arke,
        ExplorerPlusPlus,
        DoubleCommander,
        Sigma,
    }
    impl AppKind {
        pub fn name(self) -> &'static str {
            match self {
                AppKind::Rustyfiles => "rustyfiles",
                AppKind::Explorer => "Explorer",
                AppKind::Files => "Files",
                AppKind::FilePilot => "File Pilot",
                AppKind::Arke => "Arke",
                AppKind::ExplorerPlusPlus => "Explorer++",
                AppKind::DoubleCommander => "Double Commander",
                AppKind::Sigma => "Sigma",
            }
        }
        pub fn titles_its_folder(self) -> bool { true }
        pub fn opens_a_folder(self) -> bool { !matches!(self, AppKind::Sigma) }
    }

    #[derive(Debug, Clone)]
    pub struct App {
        pub kind: AppKind,
        pub exe: PathBuf,
        pub env: Vec<(String, String)>,
    }

    #[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
    pub struct OpenResult {
        pub settled_ms: f64,
        pub window_ms: f64,
        pub cpu_ms: f64,
        pub ram: u64,
        pub peak_ram: u64,
        #[serde(default)]
        pub private: u64,
        #[serde(default)]
        pub private_ws: u64,
        pub shared: bool,
        pub timed_out: bool,
        pub changes: Vec<f64>,
        pub process: String,
        #[serde(default, skip_serializing)]
        pub pid: u32,
    }

    #[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
    pub struct Machine {
        pub cpu: String,
        pub cores: u32,
        pub ram_gb: u32,
        pub windows: String,
        pub disk: String,
    }

    #[derive(Debug, Clone)]
    pub struct Picture {
        pub width: u32,
        pub height: u32,
        pub rgba: Vec<u8>,
        pub png: Vec<u8>,
    }

    #[derive(Debug, Clone, Default)]
    pub struct InProcess {
        pub ms: f64,
        pub cpu_ms: f64,
        pub extra_mb: f64,
    }

    pub fn detect() -> Vec<App> { Vec::new() }
    pub fn machine(_test_dir: &Path) -> Machine {
        Machine {
            cpu: String::new(),
            cores: std::thread::available_parallelism().map_or(4, |n| n.get() as u32),
            ram_gb: 0,
            windows: "Linux".into(),
            disk: String::new(),
        }
    }
    pub fn measure_open(_app: &App, _folder: &Path, _timeout: Duration, _cancel: &AtomicBool) -> anyhow::Result<OpenResult> {
        anyhow::bail!("benchmark not supported on Linux")
    }
    pub fn shell_copy_quiet(sources: &[PathBuf], dest_dir: &Path) -> anyhow::Result<()> {
        crate::fileops::shell_copy(sources, dest_dir, 0)
    }
    pub fn render_card(_svg: &str, _scale: f32, _fonts: &'static [&'static [u8]]) -> anyhow::Result<Picture> {
        anyhow::bail!("not supported")
    }
    pub fn close_test_windows() -> usize { 0 }
    pub fn measure_in_process<T>(f: impl FnOnce() -> T) -> (T, InProcess) {
        let t0 = std::time::Instant::now();
        let v = f();
        (v, InProcess { ms: t0.elapsed().as_secs_f64() * 1000.0, cpu_ms: 0.0, extra_mb: 0.0 })
    }
    pub fn end_process(pid: u32, _exe: &std::path::Path) -> bool {
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) == 0 }
    }
    pub fn exe_version(_exe: &std::path::Path) -> Option<String> { None }
}

pub mod cert {
    use std::path::Path;
    #[derive(Debug, Clone, Default)]
    pub struct CertInfo {
        pub subject: String,
        pub issuer: String,
        pub not_before: i64,
        pub not_after: i64,
    }
    pub fn info(_path: &Path) -> Option<CertInfo> { None }
}

pub mod compat {
    use std::path::Path;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Mode { Win95, Win98, WinXpSp2, WinXpSp3, Vista, VistaSp1, VistaSp2, Win7, Win8 }
    impl Mode {
        pub const ALL: [Mode; 9] = [Mode::Win95, Mode::Win98, Mode::WinXpSp2, Mode::WinXpSp3, Mode::Vista, Mode::VistaSp1, Mode::VistaSp2, Mode::Win7, Mode::Win8];
        pub fn layer(self) -> &'static str { "" }
        pub fn label(self) -> &'static str { "" }
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Color { C256, C16Bit }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Dpi { Application, System, SystemEnhanced }
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Compat {
        pub mode: Option<Mode>,
        pub color: Option<Color>,
        pub res_640: bool,
        pub disable_fso: bool,
        pub run_as_admin: bool,
        pub register_restart: bool,
        pub legacy_icc: bool,
        pub dpi: Option<Dpi>,
        pub other: Vec<String>,
    }
    pub fn read(_exe: &Path) -> Compat { Compat::default() }
    pub fn read_all_users(_exe: &Path) -> Compat { Compat::default() }
    pub fn write(_exe: &Path, _c: &Compat) -> anyhow::Result<()> { Ok(()) }
}

pub mod ctxmenu {
    use std::path::{Path, PathBuf};
    pub const MAX_DEFERRED: usize = 4;

    #[derive(Clone)]
    pub struct ShellIcon {
        pub width: u32,
        pub height: u32,
        pub bgra: Vec<u8>,
        pub monochrome: bool,
    }

    #[derive(Clone)]
    pub struct ShellItem {
        pub id: u32,
        pub label: String,
        pub hint: Option<String>,
        pub mnemonic: Option<char>,
        pub verb: String,
        pub icon: Option<ShellIcon>,
        pub enabled: bool,
        pub separator: bool,
        pub children: Vec<ShellItem>,
        pub deferred: Option<u8>,
    }

    #[derive(Clone)]
    pub struct ExtraItem {
        pub id: u32,
        pub label: String,
        pub enabled: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum MenuOutcome {
        Dismissed,
        Rename,
        Invoked(String),
        Custom(u32),
        OpenLocation(PathBuf),
    }

    #[derive(Clone)]
    pub enum ShellTarget {
        Items(Vec<PathBuf>),
        One(PathBuf),
        Background(PathBuf),
    }

    pub fn parse_label(s: &str) -> (String, Option<String>, Option<char>) {
        (s.replace('&', ""), None, None)
    }
    pub fn build(_owner: isize, _target: &ShellTarget, _extended: bool) -> anyhow::Result<(u64, Vec<ShellItem>)> {
        Ok((0, Vec::new()))
    }
    pub fn build_deferring(_owner: isize, _target: &ShellTarget) -> anyhow::Result<(u64, Vec<ShellItem>)> {
        Ok((0, Vec::new()))
    }
    pub fn fill_deferred(_session: u64) -> anyhow::Result<Vec<(u8, Vec<ShellItem>)>> {
        Ok(Vec::new())
    }
    pub fn invoke(_owner: isize, _session: u64, _id: u32, _screen: (i32, i32)) -> anyhow::Result<MenuOutcome> {
        Ok(MenuOutcome::Dismissed)
    }
    pub fn release(_session: u64) {}
    pub fn invoke_verb(_owner: isize, _target: &ShellTarget, _verb: &str, _screen: (i32, i32)) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn show_for_items(_owner: isize, _paths: &[PathBuf], _pt: (i32, i32), _extended: bool, _extras: &[ExtraItem]) -> anyhow::Result<MenuOutcome> {
        Ok(MenuOutcome::Dismissed)
    }
    pub fn show_for_one(_owner: isize, _path: &Path, _pt: (i32, i32), _extended: bool, _extras: &[ExtraItem]) -> anyhow::Result<MenuOutcome> {
        Ok(MenuOutcome::Dismissed)
    }
    pub fn show_for_background(_owner: isize, _dir: &Path, _pt: (i32, i32), _extended: bool, _extras: &[ExtraItem]) -> anyhow::Result<MenuOutcome> {
        Ok(MenuOutcome::Dismissed)
    }
    pub fn show_simple(_owner: isize, _pt: (i32, i32), _extras: &[ExtraItem]) -> Option<u32> {
        None
    }
}

pub mod default_fm {
    use std::path::PathBuf;

    pub const APP_NAME: &str = "rustyfiles";
    pub const CLASSES: &str = "";

    #[derive(Debug, Clone)]
    pub struct OtherHandler {
        pub command: String,
        pub program: Option<PathBuf>,
        pub program_exists: bool,
    }

    pub fn is_enabled(_classes: &str) -> bool { false }
    pub fn enable(_exe: &str, _classes: &str) -> anyhow::Result<()> {
        anyhow::bail!("default file manager registration is not implemented on Linux yet")
    }
    pub fn disable(_classes: &str) -> anyhow::Result<()> { Ok(()) }
    pub fn heal(_exe: &str, _classes: &str) -> bool { false }
    pub fn add_archives(_exe: &str, _classes: &str) -> bool { false }
    pub fn forwarded_recently(_arg: &str) -> bool { false }
    pub fn note_forward(_arg: &str) {}
    pub fn other_folder_handler(_classes: &str) -> Option<OtherHandler> { None }
    pub fn take_over_folders(_exe: &str, _classes: &str) -> anyhow::Result<()> {
        anyhow::bail!("default file manager registration is not implemented on Linux yet")
    }
    pub fn is_shell_place(_place: &str) -> bool { false }
    pub fn open_place_in_explorer(_place: &str) -> bool { false }
}

pub mod desktop {
    pub mod cover {
        pub fn is_cover(_hwnd: isize) -> bool { false }
    }
    pub mod shared_delete {
        pub const ARG: &str = "--delete-shared-desktop";
        pub fn helper_main(_args: &[String]) -> i32 { 1 }
    }
    pub mod regnotify {
        use std::sync::Arc;
        /// Windows' registry has no Linux counterpart: nothing is watched.
        pub struct RegWatch;
        pub fn watch_keys_with(_keys: &[&'static str], _subtree: bool, _on_change: Arc<dyn Fn(&'static str) + Send + Sync>) -> RegWatch { RegWatch }
    }
}

pub mod dialog_reg {
    pub const CLASSES: &str = "";
    pub const DLL_NAME: &str = "rustyfiles_dialog.so";
    pub fn is_enabled(_classes: &str) -> bool { false }
    pub fn any_ours(_classes: &str) -> bool { false }
    pub fn enable(_dll: &str, _classes: &str) -> anyhow::Result<()> { Ok(()) }
    pub fn disable(_classes: &str) -> anyhow::Result<()> { Ok(()) }
    pub fn point_to(_dll: &str, _classes: &str) -> bool { false }
    pub fn drop_dangling(_classes: &str) -> bool { false }
    pub fn registered_paths(_classes: &str) -> Vec<String> { Vec::new() }
}

pub mod dnd {
    use std::path::{Path, PathBuf};
    use crate::fileops::Transfer;
    pub fn default_transfer(sources: &[PathBuf], dest_dir: &Path, ctrl: bool, shift: bool) -> Transfer {
        if ctrl && !shift {
            return Transfer::Copy;
        }
        if shift && !ctrl {
            return Transfer::Move;
        }
        use std::os::unix::fs::MetadataExt;
        let same_dev = sources.first().and_then(|s| std::fs::metadata(s).ok()).zip(std::fs::metadata(dest_dir).ok())
            .is_some_and(|(a, b)| a.dev() == b.dev());
        if same_dev { Transfer::Move } else { Transfer::Copy }
    }
    /// What a drag ended in (Windows' DROPEFFECT: 0 none, 1 copy, 2 move, 4 link).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct DropEffect(pub u32);
    /// Dragging files out to other programs is not wired up on Linux yet: the drag ends at once with no effect.
    pub fn drag_out(_owner: isize, _ui_thread: u32, _paths: &[PathBuf]) -> anyhow::Result<DropEffect> { Ok(DropEffect(0)) }
    pub fn drag_out_copy_only(_owner: isize, _ui_thread: u32, _paths: &[PathBuf]) -> anyhow::Result<DropEffect> { Ok(DropEffect(0)) }
    pub fn is_invalid_drop(sources: &[PathBuf], dest: &Path) -> bool {
        if sources.is_empty() {
            return true;
        }
        sources.iter().any(|s| dest == s || dest.starts_with(s) || s.parent() == Some(dest))
    }
    pub fn is_invalid_drop_as(sources: &[PathBuf], dest: &Path, kind: Transfer) -> bool {
        if sources.is_empty() {
            return true;
        }
        if sources.iter().any(|s| dest == s || dest.starts_with(s)) {
            return true;
        }
        kind == Transfer::Move && sources.iter().all(|s| s.parent() == Some(dest))
    }
    pub fn set_plain_drag(_mode: u8) {}
    pub fn sweep_drag_images() {}
    pub fn drag_asked() {}
    pub fn our_drag_running() -> bool { false }
}

pub mod dock {
    pub mod layout {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum DockEdge { #[default] Bottom, Top, Left, Right }
        #[derive(Debug, Clone, Copy, Default)]
        pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
        impl Rect {
            pub fn contains(&self, x: i32, y: i32) -> bool {
                x >= self.left && x < self.right && y >= self.top && y < self.bottom
            }
        }
        pub fn set_radius(_r: f32) {}
        pub const MARGIN_BOTTOM: f32 = 4.0;
        pub const MIDDLE_HEIGHT: f32 = 72.0;
        pub const SIDE_HEIGHT: f32 = 48.0;
        pub fn px(logical: f32, scale: f32) -> i32 { (logical * scale).round() as i32 }
    }
    pub mod magnify {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum Strength { Off, Subtle, #[default] Full }
    }
    pub mod monitors {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum AppsWhere { #[default] Everywhere, WindowMonitor }
        pub fn monitor_of_window(_hwnd: isize) -> Option<isize> { None }
    }
    pub mod panel {
        pub fn show_at(_hwnd: isize, _r: super::layout::Rect) -> bool { false }
        pub fn hide(_hwnd: isize) {}
        pub fn any_button_down() -> bool { false }
        pub fn cursor() -> Option<(i32, i32)> { None }
        pub fn menu_orphaned(_outside: bool, _front_is_ours: bool, _ms: u64) -> bool { false }
    }
    pub mod preview {
        pub fn set_size(_scale: f32) {}
    }
    pub mod spring {
        pub fn curve_with(t: f32, _bounce: f32) -> f32 {
            let x = t.clamp(0.0, 1.0);
            1.0 - (1.0 - x).powi(3)
        }
    }
    pub mod startrecent {
        use std::path::PathBuf;
        pub fn recent_dir() -> Option<PathBuf> { None }
        pub fn recent_tracking_on() -> bool { false }
    }
    pub mod startuser {
        pub fn current_sid() -> Option<String> { None }
    }
    pub mod status_order {
        pub const DEFAULT: &[&str] = &[];
    }
    pub mod size_live {

        /// The smallest size the slider offers (%50).
        pub const MIN: u16 = 500;
        /// The biggest (%150).
        pub const MAX: u16 = 1500;
        /// The slider's step (%5).
        pub const STEP: u16 = 50;
        /// The dock as it always was.
        pub const DEFAULT: u16 = 1000;
        /// The last position of the slider (positions are 0..=POSITIONS).
        pub const POSITIONS: u8 = ((MAX - MIN) / STEP) as u8;

        /// The factor a value stands for.
        pub fn factor(permille: u16) -> f32 {
            f32::from(permille) / 1000.0
        }

        /// A number read from a file (or typed), cut to the range. NaN has no place on the line, so it reads as the default; the infinities
        /// and everything else outside the range go to the near end (zero and negative numbers to the smallest size).
        pub fn from_number(v: f64) -> u16 {
            if v.is_nan() {
                return DEFAULT;
            }
            // (cut before the cast: `as` saturates, but a huge float should not depend on that)
            (v * 1000.0).round().clamp(f64::from(MIN), f64::from(MAX)) as u16
        }

        /// A stored value of the wire or a test, cut to the range.
        pub fn clamp(permille: u16) -> u16 {
            permille.clamp(MIN, MAX)
        }

        /// What the four names of the older setting meant.
        pub fn from_legacy_name(name: &str) -> Option<u16> {
            match name.trim().to_ascii_lowercase().as_str() {
                "small" => Some(850),
                "medium" => Some(DEFAULT),
                "large" => Some(1200),
                "xlarge" => Some(1400),
                _ => None,
            }
        }

        /// The old name of a value that is exactly one of the four sizes. Those are still written as their names, so a file this version
        /// saves at the default (or a size the old dropdown had) is the file the old version wrote and an older build reads it.
        pub fn legacy_name(permille: u16) -> Option<&'static str> {
            match permille {
                850 => Some("small"),
                DEFAULT => Some("medium"),
                1200 => Some("large"),
                1400 => Some("xlarge"),
                _ => None,
            }
        }

        /// The slider position (0..=POSITIONS) nearest to a value: what the thumb shows for a value between two steps.
        pub fn position_of(permille: u16) -> u8 {
            ((clamp(permille) - MIN + STEP / 2) / STEP) as u8
        }

        /// The value at a slider position (a position past the end is the end).
        pub fn at_position(position: u8) -> u16 {
            MIN + STEP * u16::from(position.min(POSITIONS))
        }

        /// The value shown next to the slider: "%100" in Turkish, "100%" in English. A value between two whole percents is rounded.
        pub fn percent_text(permille: u16, turkish: bool) -> String {
            let percent = (u32::from(permille) + 5) / 10;
            if turkish { format!("%{percent}") } else { format!("{percent}%") }
        }

    }
    pub mod size {















        /// The four sizes the setting offers. `Medium` is the dock as it always was.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
        pub enum DockSize {
            Small,
            #[default]
            Medium,
            Large,
            XLarge,
        }

        impl DockSize {
            pub const ALL: [DockSize; 4] = [DockSize::Small, DockSize::Medium, DockSize::Large, DockSize::XLarge];

            /// The factor that multiplies every length of the dock.
            pub const fn factor(self) -> f32 {
                match self {
                    DockSize::Small => 0.85,
                    DockSize::Medium => 1.0,
                    DockSize::Large => 1.2,
                    DockSize::XLarge => 1.4,
                }
            }
        }

        /// The factor a caller may have been handed by something that is not a [`DockSize`] (a stale global, a test): anything that is not a
        /// sensible positive number reads as the default, and the rest is kept between half and three times the default so a wrong value
        /// cannot make the dock vanish or fill the screen.
        pub fn sane(factor: f32) -> f32 {
            if factor.is_finite() && factor > 0.0 { factor.clamp(0.5, 3.0) } else { 1.0 }
        }

        /// Device px per dock unit: the monitor's DPI scale times the dock's size factor. A broken DPI scale reads as 1.
        pub fn unit(dpi_scale: f32, factor: f32) -> f32 {
            let dpi = if dpi_scale.is_finite() && dpi_scale > 0.0 { dpi_scale } else { 1.0 };
            dpi * sane(factor)
        }


    }
    pub mod startlist {




        use std::cmp::Ordering;


        /// The Turkish alphabet in the order of CLDR's `tr` collation.
        const TURKISH: &str = "abcçdefgğhıijklmnoöpqrsştuüvwxyz";

        /// What a character sorts as, ahead of letters: symbols, then digits, then letters in the alphabet's order.
        fn rank(c: char, turkish: bool) -> u32 {
            let lower = fold_case(c, turkish);
            if let Some(i) = if turkish { TURKISH.chars().position(|a| a == lower) } else { None } {
                return 1_000 + i as u32;
            }
            if lower.is_ascii_digit() {
                return 500 + lower as u32 - '0' as u32;
            }
            if lower.is_alphabetic() {
                let base = strip_accent(lower);
                if base.is_ascii_lowercase() {
                    // the same slots as the Turkish letters of the same name, so a Turkish `c` and a Turkish `ç` are neighbours too
                    let i = if turkish { TURKISH.chars().position(|a| a == base).unwrap_or(0) } else { base as usize - 'a' as usize };
                    return 1_000 + i as u32;
                }
                // another alphabet: after the Latin letters, by code point
                return 2_000 + lower as u32;
            }
            // spaces and punctuation, by code point, before the digits
            (lower as u32).min(499)
        }

        /// Lower case by the language's rules: in Turkish `I` is the dotless `ı` and `İ` is the dotted `i`.
        fn fold_case(c: char, turkish: bool) -> char {
            match (c, turkish) {
                ('I', true) => 'ı',
                ('İ', _) => 'i',
                _ => c.to_lowercase().next().unwrap_or(c),
            }
        }

        /// A letter without its mark, for languages without that letter in their alphabet.
        fn strip_accent(c: char) -> char {
            match c {
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
                'ç' => 'c',
                'è' | 'é' | 'ê' | 'ë' => 'e',
                'ì' | 'í' | 'î' | 'ï' | 'ı' => 'i',
                'ñ' => 'n',
                'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
                'ù' | 'ú' | 'û' | 'ü' => 'u',
                'ý' | 'ÿ' => 'y',
                'ş' => 's',
                'ğ' => 'g',
                other => other,
            }
        }

        /// The sort key of a name: one rank per character. Names are compared by this first, so `Çalış` comes after `Cep` and before `Dosya`
        /// in Turkish, and `ı` before `i`.
        pub fn key(name: &str, turkish: bool) -> Vec<u32> {
            name.trim().chars().map(|c| rank(c, turkish)).collect()
        }

        /// The order of two names.
        pub fn compare(a: &str, b: &str, turkish: bool) -> Ordering {
            key(a, turkish)
                .cmp(&key(b, turkish))
                // the same letters in a different case or with different marks: a stable, deterministic order
                .then_with(|| a.to_lowercase().cmp(&b.to_lowercase()))
                .then_with(|| a.cmp(b))
        }


    }
    pub mod thin {
        use super::layout::{MARGIN_BOTTOM, MIDDLE_HEIGHT, px};
        pub const INTENT_SLACK: f32 = 5.0;
        pub const INTENT_MS: u64 = 50;
        /// Where the pointer has been resting, and since when.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Intent {
            rest: Option<(i32, i32, u64)>,
        }
        impl Intent {
            pub fn inside(&mut self, now: u64, x: i32, y: i32, slack: i32) -> bool {
                match self.rest {
                    Some((rx, ry, since)) if (x - rx).abs() <= slack && (y - ry).abs() <= slack => now.saturating_sub(since) >= INTENT_MS,
                    _ => {
                        self.rest = Some((x, y, now));
                        false
                    }
                }
            }
            pub fn outside(&mut self) {
                self.rest = None;
            }
        }
        /// The band's thickness in device px (no dock runs on Linux; kept for the settings' arithmetic).
        pub fn reserved_thickness(unit: f32, thin: bool) -> i32 {
            if thin { px(24.0, unit) } else { px(MIDDLE_HEIGHT + MARGIN_BOTTOM, unit) }
        }
    }
    pub mod island {
        pub fn raise(_hwnd: isize) {}
        pub fn make_popup(_hwnd: isize) -> anyhow::Result<()> { Ok(()) }
    }
    pub fn foreground_root() -> isize { 0 }
}


pub mod ethernet {}

pub mod everything {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    pub fn available() -> bool { false }
    pub fn folder_sizes(_dirs: &[PathBuf]) -> HashMap<PathBuf, u64> { HashMap::new() }
    pub fn forget(_parent: &Path) {}
}

pub mod explorer_catch {
    use std::path::PathBuf;
    use std::time::Duration;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Caught {
        pub folder: PathBuf,
        pub selected: Option<PathBuf>,
    }

    pub fn set(_on: bool, _cb: impl Fn(Caught) + Send + 'static) {}
    pub fn quiet_for(_d: Duration) {}
    pub fn args_for(_c: &Caught) -> Vec<String> { Vec::new() }
}

pub mod extpin {}

pub mod folder_custom {
    use std::path::Path;
    #[derive(Debug, Clone, Default)]
    pub struct FolderIcon {
        pub file: String,
        pub index: i32,
        pub localized: bool,
    }
    pub fn expand_env(s: &str) -> String { s.to_string() }
    pub fn folder_icon(_dir: &Path) -> Option<(String, i32)> { None }
    pub fn folder_icon_info(_dir: &Path) -> Option<FolderIcon> { None }
    pub fn pick_icon<O>(_owner: O, _file: &str, _index: i32) -> Option<(String, i32)> { None }
    pub fn set_folder_icon(_dir: &Path, _icon: Option<(&str, i32)>) -> anyhow::Result<()> { Ok(()) }
}

pub mod ftp {
    use std::path::Path;
    pub fn is_ftp(p: &Path) -> bool {
        let s = p.to_string_lossy().to_ascii_lowercase();
        s.starts_with("ftp://") || s.starts_with("ftps://")
    }
    pub fn list(_url: &str) -> anyhow::Result<Vec<rf_core::Entry>> { anyhow::bail!("FTP not enabled yet") }
    pub fn download(_url: &str, _dest: &Path) -> anyhow::Result<()> { anyhow::bail!("FTP not enabled yet") }
    pub fn download_into(_url: &str, _is_dir: bool, _dest_dir: &Path) -> std::io::Result<std::path::PathBuf> {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "FTP not enabled yet"))
    }
    pub fn upload(_src: &Path, _url: &str) -> anyhow::Result<()> { anyhow::bail!("FTP not enabled yet") }
    pub fn upload_tree(_src: &Path, _url: &str) -> anyhow::Result<()> { anyhow::bail!("FTP not enabled yet") }
    pub fn delete(_url: &str, _is_dir: bool) -> anyhow::Result<()> { anyhow::bail!("FTP not enabled yet") }
    pub fn make_dir(_url: &str, _name: &str) -> anyhow::Result<()> { anyhow::bail!("FTP not enabled yet") }
    pub fn rename(_url: &str, _new_name: &str) -> anyhow::Result<()> { anyhow::bail!("FTP not enabled yet") }
    pub fn wininet_message(e: &anyhow::Error) -> String { e.to_string() }
    pub fn is_remote(_path: &std::path::Path) -> bool { false }
}

pub mod glass {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum CaptureMode { #[default] Off, Affinity, Legacy }
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub enum GlassState { #[default] Off, Starting, Running, Failed(String) }
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct LookParams {
        pub frost: f32,
        pub tint: f32,
        pub refraction: f32,
        pub saturation: f32,
    }
    impl LookParams {
        pub const DEFAULT: Self = Self { frost: 0.0, tint: 0.0, refraction: 0.0, saturation: 1.0 };
    }
    pub fn capture_mode() -> CaptureMode { CaptureMode::Off }
    pub fn state(_hwnd: isize) -> GlassState { GlassState::Off }
    pub fn attach(_hwnd: isize, _dark: bool) -> bool { false }
    pub fn detach(_hwnd: isize) {}
    pub fn set_dark(_hwnd: isize, _dark: bool) {}
    pub fn set_look(_look: LookParams) {}
    pub fn set_freezable(_hwnd: isize, _on: bool) {}
    pub fn set_freeze_when_behind(_on: bool) {}
    pub fn pointer_over(_hwnd: isize) {}
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Shadow {
        pub opacity: f32,
        pub dy: f32,
        pub blur: f32,
    }
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct GlassOptions {
        pub dark: bool,
        pub radius_px: Option<f32>,
        pub cut_corners: bool,
        pub shape: Option<[f32; 4]>,
        pub shadow: Option<Shadow>,
    }
    impl GlassOptions {
        pub const fn window(dark: bool) -> GlassOptions {
            GlassOptions { dark, radius_px: None, cut_corners: false, shape: None, shadow: None }
        }
    }
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct LensSpec {
        pub key: u64,
        pub rect: [f32; 4],
        pub clip: [f32; 4],
        pub radius: f32,
    }
    pub fn attach_with(_hwnd: isize, _opts: GlassOptions) -> bool { false }
    pub fn exclude_from_capture(_hwnd: isize, _on: bool) {}
    pub fn lift_leftover_exclusion(_hwnd: isize) {}
    pub fn set_lens(_hwnd: isize, _slot: u8, _lens: Option<LensSpec>, _animate: bool) {}
    pub fn set_rim_cap(_hwnd: isize, _cap: Option<f32>) {}
}

pub mod hotkey {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum HotkeyError {
        Invalid,
        Taken,
    }
    impl std::fmt::Display for HotkeyError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{self:?}")
        }
    }
    impl std::error::Error for HotkeyError {}
    pub fn set_handler(_f: impl Fn() + Send + 'static) {}
    pub fn set(_keys: Option<&str>) -> Result<(), HotkeyError> { Ok(()) }
}

pub mod indexer {
    use std::path::{Path, PathBuf};
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum State { Building, Ready, Failed }
    pub fn start(_roots: Vec<PathBuf>, _dir: PathBuf) {}
    pub fn stop() {}
    pub fn status() -> Vec<(PathBuf, State, usize, usize)> { Vec::new() }
    pub fn local_roots(_hard_drives: bool) -> Vec<PathBuf> { Vec::new() }
    pub fn network_roots() -> Vec<PathBuf> { Vec::new() }
    pub fn roots_for_letters(_letters: &[String]) -> Vec<PathBuf> { Vec::new() }
    pub fn running() -> bool { false }
    pub fn search(_query: &str, _under: &Path, _include_hidden: bool, _max: usize) -> Option<Vec<PathBuf>> { None }
    pub fn search_ranked(_query: &str, _under: &Path, _include_hidden: bool, _max: usize, _rank: &(dyn Fn(&str) -> Option<i32> + Sync)) -> Option<Vec<(i32, PathBuf)>> { None }
    pub fn release_drive(_letter: char) -> usize { 0 }
}

pub mod inputlang {
    pub const SETTINGS_ARG: &str = "--ime-settings";
    pub fn settings_helper_main(_args: &[String]) -> i32 { 1 }
}

pub mod internet_shortcut {
    use std::path::Path;
    #[derive(Debug, Clone, Default)]
    pub struct InternetShortcut {
        pub url: String,
    }
    pub fn read(path: &Path) -> Result<InternetShortcut, String> {
        let txt = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        for line in txt.lines() {
            if let Some(u) = line.trim().strip_prefix("URL=") {
                return Ok(InternetShortcut { url: u.trim().to_string() });
            }
        }
        Ok(InternetShortcut::default())
    }
    pub fn save(path: &Path, _shortcut: &InternetShortcut, url: &str) -> Result<InternetShortcut, String> {
        std::fs::write(path, format!("[InternetShortcut]\nURL={url}\n")).map_err(|e| e.to_string())?;
        Ok(InternetShortcut { url: url.to_string() })
    }
}

pub mod journal {}

pub mod jumplist {
    use std::path::{Path, PathBuf};
    pub const NEW_WINDOW_ARG: &str = "--new-window";
    pub type Category = (String, Vec<(String, PathBuf)>);
    pub fn set(_exe: &Path, _tasks: &[(&str, &str)], _categories: &[Category]) -> anyhow::Result<()> { Ok(()) }
}

pub mod jumplists {}

pub mod keys {
    pub fn shift_down() -> bool { false }
    pub fn ctrl_down() -> bool { false }
    pub fn alt_down() -> bool { false }
    pub fn shifted_char(_vk: u16) -> Option<String> { None }
    pub fn left_button_down() -> bool { false }
}

pub mod libraries {
    use std::path::PathBuf;
    #[derive(Debug, Clone)]
    pub struct Library {
        pub file: PathBuf,
        pub name: String,
        pub folders: Vec<PathBuf>,
        pub default_save: Option<PathBuf>,
    }
    pub fn list() -> Vec<Library> { Vec::new() }
    pub fn load(_path: &std::path::Path) -> Option<Library> { None }
}

pub mod localized {
    use std::path::{Path, PathBuf};
    pub fn expand_env(s: &str) -> String { s.to_string() }
    pub fn is_network(p: &Path) -> bool { crate::drives::is_network_path(p) }
    pub fn is_known(_p: &Path) -> bool { false }
    pub fn folder_label(_p: &Path, _attrs: Option<u32>) -> Option<std::sync::Arc<str>> { None }
    pub fn label_if_known(_p: &Path) -> Option<std::sync::Arc<str>> { None }
    pub fn warm<I: IntoIterator<Item = PathBuf>>(_dirs: I) -> usize { 0 }
}

pub mod lockers {
    use std::path::PathBuf;
    pub const MAX_FILES: usize = 2000;
    #[derive(Debug, Clone)]
    pub struct Locker {
        pub pid: u32,
        pub name: String,
    }

    /// Validate a `u32` PID before passing it to `libc::kill`.
    /// Rejects 0 (own process group), 1 (init), our own PID, and any value
    /// above `i32::MAX` (which would wrap negative and signal a process group).
    fn target_pid(pid: u32) -> Option<libc::pid_t> {
        if pid <= 1 || pid == std::process::id() {
            return None;
        }
        let raw = libc::pid_t::try_from(pid).ok()?;
        (raw > 1).then_some(raw)
    }

    pub fn who_holds(_paths: &[PathBuf]) -> anyhow::Result<Vec<Locker>> { Ok(Vec::new()) }
    pub fn working_in(_dirs: &[PathBuf]) -> Vec<Locker> { Vec::new() }
    pub fn can_close(l: &Locker) -> bool { target_pid(l.pid).is_some() }
    pub fn ask_to_close(pid: u32) -> usize {
        let Some(raw) = target_pid(pid) else { return 0; };
        if unsafe { libc::kill(raw, libc::SIGTERM) } == 0 { 1 } else { 0 }
    }
    pub fn end(pid: u32) -> anyhow::Result<()> {
        let Some(raw) = target_pid(pid) else {
            anyhow::bail!("refusing to terminate invalid or protected pid {pid}");
        };
        if unsafe { libc::kill(raw, libc::SIGKILL) } != 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() != Some(libc::ESRCH) {
                return Err(err.into());
            }
        }
        Ok(())
    }
    pub fn running(pid: u32) -> bool {
        let Some(raw) = target_pid(pid) else { return false; };
        if unsafe { libc::kill(raw, 0) } == 0 {
            true
        } else {
            std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
        }
    }
}

pub mod menu_theme {
    pub fn set_wanted(_dark: Option<bool>) {}
}

pub mod mft {}

pub mod nameindex {
    use std::path::PathBuf;
    pub fn default_excluded_names() -> &'static [&'static str] {
        &[".git", "node_modules", "target", ".cache", "__pycache__"]
    }
    pub fn set_excluded(_dirs: &[PathBuf]) {}
}

pub mod neighbours {
    pub const ARG: &str = "--open-with-folder";
    pub fn helper_main() -> i32 { 0 }
    pub fn opens_in_packaged_app(_p: &std::path::Path) -> bool { false }
    pub fn sort_property(_k: rf_core::sort::SortKey) -> &'static str { "" }
    pub fn launch(_file: &std::path::Path, _prop: &str, _all: bool) -> anyhow::Result<()> { Ok(()) }
}

pub mod netprobe {}

pub mod network {
    use std::path::{Path, PathBuf};
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LinkType { Wifi, Ethernet, Other }
    #[derive(Debug, Clone)]
    pub struct Share {
        pub name: String,
        pub remark: String,
    }
    pub fn server_root(_p: &Path) -> Option<String> { None }
    pub fn shares(_server: &str) -> std::io::Result<Vec<Share>> { Ok(Vec::new()) }
    pub fn lan_link() -> Option<(LinkType, u32)> { None }
    pub fn network_shortcuts() -> Vec<(String, PathBuf)> { Vec::new() }
    pub fn map_drive_dialog(_owner: isize) {}
    pub fn disconnect_drive_dialog(_owner: isize) {}
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum SignInPlace { Drive(char), Share(String) }
    pub fn sign_in_place(_path: &std::path::Path) -> Option<SignInPlace> { None }
    pub fn sign_in(_place: &SignInPlace) -> bool { false }
    pub fn sign_in_error(_message: &str) -> bool { false }
}

pub mod overlays {
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    pub fn indexes(_dir: &Path, _names: Vec<String>, _cancel: Arc<AtomicBool>) -> Vec<(String, i32)> { Vec::new() }
    pub fn picture(_index: i32, _size: u32) -> Option<crate::thumbs::Bgra> { None }
}

pub mod pkgverbs {
    use std::path::PathBuf;
    #[derive(Debug, Clone)]
    pub struct IconSpec {
        pub path: PathBuf,
        pub index: Option<i32>,
    }
    #[derive(Debug, Clone)]
    pub struct Shown {
        pub id: usize,
        pub title: String,
        pub icon: Option<IconSpec>,
        pub enabled: bool,
        pub sub: Vec<Shown>,
    }
    pub fn for_items(_paths: &[PathBuf], _background: bool) -> Vec<Shown> { Vec::new() }
    pub fn invoke(_id: usize) -> anyhow::Result<()> { Ok(()) }
    pub fn load_icon(_spec: &IconSpec, _size: u32) -> Option<crate::thumbs::Bgra> { None }
}

pub mod press_activate {
    pub fn install(_hwnd: isize) {}
    pub fn press_on_item() {}
}

pub mod preview_host {
    use std::path::Path;
    #[derive(Debug, Clone, Copy, Default)]
    pub struct Colors { pub background: u32, pub text: u32 }
    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct MediaState {
        pub playing: bool,
        pub position: f64,
        pub duration: f64,
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MediaEvent { Playing(bool), DoubleClick }
    pub fn handler_for(_path: &Path) -> Option<u32> { None }
    pub fn is_playable(_path: &Path) -> bool { false }
    pub fn mf_decodes(_codec: &str) -> bool { false }
    pub fn begin_show(_hwnd: isize) -> u64 { 0 }
    pub fn show_gen<R>(_epoch: u64, _hwnd: isize, _path: &Path, _rect: R, _colors: &Colors) -> bool { false }
    pub fn reposition<R>(_rect: R) {}
    pub fn hide() {}
    pub fn detach_for_hide() {}
    pub fn detach_from(_hwnd: isize) {}
    pub fn set_media_events(_cb: impl Fn(MediaEvent) + Send + 'static) {}
    pub fn media_play(_hwnd: isize, _path: &Path, _rect: Option<rf_win32_compat::Win32::Foundation::RECT>) {}
    pub fn media_play_from(_hwnd: isize, _path: &Path, _rect: Option<rf_win32_compat::Win32::Foundation::RECT>, _from: Option<f64>) {}
    pub fn media_pause() {}
    pub fn media_toggle() -> Option<bool> { None }
    pub fn media_seek(_fraction: f64) {}
    pub fn media_reposition<R>(_rect: R) {}
    pub fn media_state() -> Option<MediaState> { None }
    pub fn host_exists() -> bool { false }
    pub fn release_paths(_paths: &[std::path::PathBuf], _wait: std::time::Duration) -> bool { true }
    pub fn set_holes<R>(_holes: Vec<R>) {}
}

pub mod propcols {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;
    use rf_core::propcols::{PropCell, PropKind};

    #[derive(Debug, Clone)]
    pub struct PropInfo {
        pub canonical: String,
        pub display: String,
        pub kind: PropKind,
        pub default_width: u16,
        pub multiple: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Listing { Viewable, Column }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ReadFail { Timeout, Unavailable, OnlineOnly }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BatchEnd { Finished, Cancelled, Stalled }

    pub trait PropSource: Send + Sync {
        fn read(&self, path: &Path, names: &[Arc<str>]) -> Result<Vec<PropCell>, ReadFail>;
    }

    pub struct SystemSource;
    impl SystemSource {
        pub fn new(_limit: Duration) -> Self { Self }
        pub fn with_flags(_limit: Duration, _flags: i32) -> Self { Self }
    }
    impl PropSource for SystemSource {
        fn read(&self, _path: &Path, _names: &[Arc<str>]) -> Result<Vec<PropCell>, ReadFail> {
            Err(ReadFail::Unavailable)
        }
    }

    #[derive(Debug, Clone)]
    pub struct QueueJob {
        pub path: PathBuf,
        pub size: u64,
        pub modified_ms: i64,
    }

    pub struct Done {
        pub job: QueueJob,
        pub names: Arc<[Arc<str>]>,
        pub result: Result<Vec<PropCell>, ReadFail>,
    }

    pub struct ReadQueue;
    impl ReadQueue {
        pub fn new(_src: Arc<dyn PropSource>, _sink: impl Fn(Done) + Send + Sync + 'static) -> Self { Self }
        pub fn replace(&self, _names: Arc<[Arc<str>]>, _jobs: Vec<QueueJob>) {}
        pub fn clear(&self) {}
        pub fn waiting(&self) -> usize { 0 }
        pub fn paused(&self) -> bool { false }
    }

    pub fn list_properties(_which: Listing) -> Vec<PropInfo> { Vec::new() }
    pub fn describe(names: &[Arc<str>]) -> Vec<Option<PropInfo>> { vec![None; names.len()] }
    pub fn read_batch<T>(
        _src: &dyn PropSource,
        _jobs: impl IntoIterator<Item = (T, PathBuf)>,
        _names: &[Arc<str>],
        _cancel: &AtomicBool,
        _on_result: impl FnMut(T, Result<Vec<PropCell>, ReadFail>),
    ) -> BatchEnd {
        BatchEnd::Finished
    }
    /// Whether the file's properties may be read at all (a folder's may not).
    pub fn precheck(attributes: u32) -> Result<(), ReadFail> {
        if attributes & 0x10 != 0 { Err(ReadFail::Unavailable) } else { Ok(()) }
    }
}

pub mod props {
    use std::path::Path;
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Editable {
        pub title: String,
        pub subject: String,
        pub tags: String,
        pub comment: String,
        pub authors: String,
    }
    pub fn media_props(_path: &Path) -> Vec<(&'static str, String)> { Vec::new() }
    pub fn editable(_path: &Path) -> Option<Editable> { None }
    pub fn set_editable(_path: &Path, _old: &Editable, _new: &Editable) -> anyhow::Result<()> { Ok(()) }
}

pub mod recycle_settings {
    pub struct SystemBinSettings;
    impl rf_core::recycle_bin::BinSettingsStore for SystemBinSettings {
        fn read(&self) -> anyhow::Result<rf_core::recycle_bin::BinSettings> {
            Ok(rf_core::recycle_bin::BinSettings {
                volumes: Vec::new(),
                confirm_delete: false,
                confirm_locked: true,
            })
        }
        fn write(&self, _changes: &rf_core::recycle_bin::Changes) -> anyhow::Result<()> {
            Ok(())
        }
    }
}

pub mod removal {
    pub fn start(_on_eject: impl Fn(char, std::sync::mpsc::Sender<()>) + Send + 'static) {}
}

pub mod scrollbars {
    pub fn always_shown() -> bool { false }
}

pub mod security {
    use std::ffi::CStr;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::Path;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Right { Full, Modify, ReadExecute, List, Read, Write, Special }
    pub const RIGHTS: [Right; 7] = [Right::Full, Right::Modify, Right::ReadExecute, Right::List, Right::Read, Right::Write, Right::Special];
    #[derive(Debug, Clone, Default)]
    pub struct Entry {
        pub name: String,
        pub sid: String,
        pub allow: u32,
        pub deny: u32,
    }
    #[derive(Debug, Clone, Default)]
    pub struct Security {
        pub owner: Option<String>,
        pub group: Option<String>,
        pub uid: u32,
        pub gid: u32,
        pub mode: u32,
        pub entries: Vec<Entry>,
        pub null_dacl: bool,
        pub protected: bool,
    }

    fn user_name(uid: u32) -> String {
        unsafe {
            let pw = libc::getpwuid(uid as libc::uid_t);
            if !pw.is_null() && !(*pw).pw_name.is_null() {
                if let Ok(s) = CStr::from_ptr((*pw).pw_name).to_str() {
                    return format!("{s} ({uid})");
                }
            }
        }
        format!("uid:{uid}")
    }

    fn group_name(gid: u32) -> String {
        unsafe {
            let gr = libc::getgrgid(gid as libc::gid_t);
            if !gr.is_null() && !(*gr).gr_name.is_null() {
                if let Ok(s) = CStr::from_ptr((*gr).gr_name).to_str() {
                    return format!("{s} ({gid})");
                }
            }
        }
        format!("gid:{gid}")
    }

    /// Formats a POSIX mode bitmask as e.g. `rwxr-xr-x (0755)`.
    pub fn format_mode(mode: u32) -> String {
        let bits = mode & 0o7777;
        let mut s = String::with_capacity(9);
        for shift in [6, 3, 0] {
            s.push(if bits & (4 << shift) != 0 { 'r' } else { '-' });
            s.push(if bits & (2 << shift) != 0 { 'w' } else { '-' });
            s.push(if bits & (1 << shift) != 0 { 'x' } else { '-' });
        }
        format!("{s} ({bits:04o})")
    }

    pub fn read(path: &Path) -> anyhow::Result<Security> {
        let m = std::fs::metadata(path)?;
        let uid = m.uid();
        let gid = m.gid();
        let mode = m.mode() & 0o7777;
        Ok(Security {
            owner: Some(user_name(uid)),
            group: Some(group_name(gid)),
            uid,
            gid,
            mode,
            entries: Vec::new(),
            null_dacl: false,
            protected: false,
        })
    }

    pub fn set_mode(path: &Path, mode: u32) -> anyhow::Result<()> {
        let perms = std::fs::Permissions::from_mode(mode & 0o7777);
        std::fs::set_permissions(path, perms)?;
        Ok(())
    }

    pub fn ticks(_mask: u32, _is_dir: bool) -> Vec<Right> { Vec::new() }
}

pub mod sendto {
    use std::path::PathBuf;
    #[derive(Debug, Clone)]
    pub struct Target {
        pub name: String,
        pub path: PathBuf,
    }
    pub fn folder() -> Option<PathBuf> { None }
    pub fn targets() -> Vec<Target> { Vec::new() }
    pub fn send(_owner: isize, _target: &std::path::Path, _paths: &[PathBuf]) -> anyhow::Result<()> { Ok(()) }
    pub fn drop_on(_owner: isize, _target: &std::path::Path, _paths: &[PathBuf]) -> anyhow::Result<()> {
        anyhow::bail!("drop_on not implemented on Linux yet")
    }
}

pub mod settingscat {
    use std::path::Path;
    use std::sync::Arc;
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Launch {
        Page(String),
        Control(String),
        Command(String),
        Shell(String),
    }
    impl Launch {
        pub fn encode(&self) -> String { String::new() }
        pub fn decode(_s: &str) -> Option<Launch> { None }
        pub fn is_classic(&self) -> bool { false }
    }
    #[derive(Debug, Clone)]
    pub struct Entry {
        pub name: String,
        pub place: String,
        pub keywords: String,
        pub launch: Launch,
    }
    pub fn get_or_start(_cache_dir: &Path) -> Option<Arc<Vec<Entry>>> { None }
    pub fn open(_l: &Launch) -> anyhow::Result<()> { Ok(()) }
}

pub mod share {
    use std::path::PathBuf;
    pub struct Prepared;
    pub fn prepare(_paths: &[PathBuf]) -> anyhow::Result<Prepared> {
        anyhow::bail!("Windows share sheet is not available on Linux")
    }
    pub fn show(_hwnd: isize, _items: Prepared, _title: &str) -> anyhow::Result<()> { Ok(()) }
}

pub mod shell_switch {
    use std::path::{Path, PathBuf};
    pub fn is_on(_guard: &Path) -> bool { false }
    pub fn set(_guard: &Path, _on: bool) -> anyhow::Result<()> { Ok(()) }
    pub fn guard_next_to(_exe: &Path) -> Option<PathBuf> { None }
    pub fn undo_for_uninstall() -> bool { false }
}

pub mod shell_window {
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    pub fn wait_for_select(_dir: &Path, _timeout: Duration) -> Option<PathBuf> { None }
}

pub mod shellfolder {
    use std::path::PathBuf;
    pub const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
    pub const NETWORK: &str = "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Place {
        pub parsing: String,
        pub name: String,
        pub fs_path: Option<PathBuf>,
    }
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShellChild {
        pub name: String,
        pub parsing: String,
        pub is_folder: bool,
        pub fs_path: Option<PathBuf>,
        pub size: Option<u64>,
        pub modified_ms: Option<i64>,
        pub created_ms: Option<i64>,
    }
    pub fn is_namespace_name(_s: &str) -> bool { false }
    pub fn browsable(_s: &str) -> Option<Place> { None }
    pub fn display_name(_parsing: &str) -> Option<String> { None }
    pub fn parent(_parsing: &str) -> Option<Place> { None }
    pub fn devices() -> Vec<ShellChild> { Vec::new() }
    pub fn list(_parsing: &str, _cancel: &dyn Fn() -> bool, _on_batch: &mut dyn FnMut(Vec<ShellChild>)) -> anyhow::Result<usize> { Ok(0) }
    pub fn to_lines(_children: &[ShellChild]) -> String { String::new() }
    pub fn from_lines(_s: &str) -> Vec<ShellChild> { Vec::new() }
    pub fn copy_out(_sources: &[String], _dest: &std::path::Path) -> anyhow::Result<bool> { Ok(false) }
    pub fn open(_parsing: &str) -> anyhow::Result<()> { Ok(()) }
    pub fn last_segment(parsing: &str) -> &str { parsing.rsplit('/').next().unwrap_or(parsing) }
}

pub mod shellhost {
    pub mod ready {
        pub const VAR: &str = "RUSTYFILES_SHELL_READY_EVENT";
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ShellMode { Beside, Shell }
    pub mod mode {
        pub use super::ShellMode;
        pub fn detect() -> ShellMode { ShellMode::Beside }
    }
}

pub mod shortcut {
    use std::path::{Path, PathBuf};
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct ShortcutInfo {
        pub target: PathBuf,
        pub args: String,
        pub working_dir: PathBuf,
        pub icon: String,
        pub icon_index: i32,
    }
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Details {
        pub target: String,
        pub args: String,
        pub working_dir: String,
        pub comment: String,
        pub show: i32,
        pub hotkey: u16,
        pub icon: String,
        pub icon_index: i32,
        pub run_as_admin: bool,
    }
    pub fn resolve(path: &Path) -> anyhow::Result<ShortcutInfo> {
        let target = std::fs::read_link(path)?;
        Ok(ShortcutInfo { target, ..Default::default() })
    }
    pub fn create(link_path: &Path, target: &Path) -> anyhow::Result<()> {
        std::os::unix::fs::symlink(target, link_path)?;
        Ok(())
    }
    pub fn details(_path: &Path) -> anyhow::Result<Details> { Ok(Details::default()) }
    pub fn save(_path: &Path, _d: &Details) -> anyhow::Result<()> { Ok(()) }
    pub fn hotkey_text(_hotkey: u16) -> String { String::new() }
    pub fn is_access_denied(e: &anyhow::Error) -> bool {
        e.chain().any(|c| c.downcast_ref::<std::io::Error>().is_some_and(|io| io.kind() == std::io::ErrorKind::PermissionDenied))
    }
}

pub mod signature {
    use std::path::Path;
    #[derive(Debug, Clone, Default)]
    pub struct Signature {
        pub signer: String,
        pub issuer: String,
        pub digest: String,
        pub timestamp_ms: Option<i64>,
    }
    #[derive(Debug, Clone)]
    pub struct Signatures {
        pub list: Vec<Signature>,
        pub verdict: Result<(), String>,
    }
    impl Default for Signatures {
        fn default() -> Self { Self { list: Vec::new(), verdict: Ok(()) } }
    }
    pub fn read(_path: &Path) -> Option<Signatures> { None }
}

pub mod snip {}

pub mod sound {
    pub fn notify() {}
    pub fn error() {}
}

pub mod startup {}

pub mod statepipe {
    use std::time::Duration;
    pub fn pipe_name() -> String { String::new() }
    pub fn serve(_answer: impl Fn() -> String + Send + 'static) -> bool { false }
    pub fn ask(_wait: Duration) -> Option<String> { None }
}

pub mod stayup {}

pub mod switcher {
    pub mod activate {
        pub trait ActivateOps {}
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Outcome { Done, Gone, Flashed }
        pub struct Win32Ops;
        impl ActivateOps for Win32Ops {}
        pub fn activate(_ops: &mut dyn ActivateOps, _hwnd: isize) -> Outcome { Outcome::Gone }
    }
}

pub mod syncroots {
    use std::path::PathBuf;
    #[derive(Debug, Clone)]
    pub struct SyncRoot {
        pub id: String,
        pub name: String,
        pub path: PathBuf,
    }
    pub fn list() -> Vec<SyncRoot> { Vec::new() }
    pub fn pinned_folders() -> Vec<SyncRoot> { Vec::new() }
}

pub mod sysparams {
    pub fn client_area_animation() -> bool { true }
    pub fn snap_to_default_button() -> bool { false }
    pub fn put_pointer_in(_hwnd: isize, _x: i32, _y: i32) -> bool { false }
}

pub mod sysstatus {}
pub mod taskbar_autohide {
    pub fn release(_exe: &std::path::Path) {}
}
pub mod taskbar_hide {}

pub mod taskbar_progress {
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum State { None, Busy, Normal(f32), Paused(f32), Error(f32) }
    pub fn set(_hwnd: isize, _state: State) {}
}

pub mod tasklist {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Changes {
        pub list: bool,
        pub titles: bool,
        pub active: bool,
    }
    pub struct TaskWatch {
        _private: (),
    }
    pub fn watch(_on_change: impl Fn(Changes) + Send + 'static) -> anyhow::Result<TaskWatch> {
        anyhow::bail!("the task list is not available on Linux")
    }
    pub fn processes_with_task_windows(_exe: &std::path::Path) -> Vec<u32> { Vec::new() }
    #[derive(Clone, Debug)]
    pub struct Task {
        pub hwnd: isize,
        pub title: String,
        pub pid: u32,
        pub exe: Option<std::path::PathBuf>,
        pub app_id: Option<String>,
        pub minimized: bool,
    }
    pub fn tasks() -> Vec<Task> { Vec::new() }
}
pub mod toasts {}

pub mod tray {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TrayEvent { Open, NewWindow, Settings, Quit }
    #[derive(Debug, Clone, Default)]
    pub struct Labels {
        pub tooltip: String,
        pub open: String,
        pub new_window: String,
        pub settings: String,
        pub quit: String,
    }
    pub fn set_handler(_f: impl Fn(TrayEvent) + Send + 'static) {}
    pub fn show(_labels: Labels) {}
    pub fn hide() {}
    pub fn notify(title: &str, body: &str) {
        let _ = std::process::Command::new("notify-send").args(["--app-name=RustyFiles", title, body]).spawn();
    }
}

pub mod tray_wire {}
pub mod trayhost {}

pub mod ui_watch {
    pub fn start(_what: &'static str) {}
}

pub mod usn {
    #[derive(Debug, Clone, Copy)]
    pub struct Gap;
}

pub mod vfiles {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Clash { KeepBoth, Skip, Replace }
    #[derive(Debug, Clone, Default)]
    pub struct Progress<'a> {
        pub bytes: (u64, u64),
        pub files: (usize, usize),
        pub current: Option<&'a str>,
    }
    #[derive(Debug, Clone, Default)]
    pub struct Pasted {
        pub arrived: Vec<PathBuf>,
        pub failed: usize,
        pub first_error: Option<String>,
        pub cancelled: bool,
    }
    pub fn clipboard_has() -> bool { false }
    pub fn clipboard_clashes(_dest: &Path) -> anyhow::Result<Vec<String>> { Ok(Vec::new()) }
    pub fn paste_clipboard_with(_dest: &Path, _clash: Clash, _progress: &mut dyn FnMut(Progress), _cancel: &AtomicBool) -> anyhow::Result<Pasted> {
        Ok(Pasted::default())
    }
    pub fn drag_paths(_data: *mut std::ffi::c_void, _fetch: bool) -> Option<Vec<PathBuf>> { None }
    pub fn keep_dropped(paths: Vec<PathBuf>) -> Vec<PathBuf> { paths }
}

pub mod weather {}

pub mod weather_location {
    pub fn windows_permission_cached() -> bool { false }
}

pub mod winkey {}
pub mod workfit {}

pub mod wsearch {
    use std::path::{Path, PathBuf};
    #[derive(Debug, Clone)]
    pub struct Hit {
        pub path: PathBuf,
        pub entry: rf_core::Entry,
    }
    pub fn is_indexed(_root: &Path) -> bool { false }
    pub fn search(
        _root: &Path,
        _query: &str,
        _max: usize,
        _cancel: &dyn Fn() -> bool,
        _on_batch: &mut dyn FnMut(Vec<Hit>),
    ) -> anyhow::Result<u64> {
        Ok(0)
    }
}
