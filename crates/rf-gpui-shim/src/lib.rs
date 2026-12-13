//! On Linux the window, renderer and drag and drop come from upstream GPUI's own backend. The app
//! still names a few switches of its Windows fork (`gpui_windows`); this crate gives them the same
//! names, so they compile and do nothing (or keep a value nobody reads).

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

/// Keep owner windows looking active while an app popup menu has focus (Windows only).
pub static KEEP_ACTIVE_LOOK: AtomicBool = AtomicBool::new(false);
/// Smooth wheel scrolling on/off (Windows only).
pub static SMOOTH_SCROLL: AtomicBool = AtomicBool::new(true);

/// The app's own light / dark for window frames (`None`: follow the system). The compositor draws
/// the frame on Linux, so this is kept but not applied.
pub fn set_frame_dark(_dark: Option<bool>) {}

pub mod dnd_hint {
    use super::*;

    pub const NONE: u32 = 0;
    pub const COPY: u32 = 1;
    pub const MOVE: u32 = 2;
    pub const LINK: u32 = 4;

    static HINT: AtomicU32 = AtomicU32::new(COPY);

    /// Every effect: GPUI's Linux backend does not report what the drag's source allows.
    pub fn allowed() -> u32 {
        COPY | MOVE | LINK
    }
    pub fn right_button() -> bool {
        false
    }
    pub fn set(effect: u32) {
        HINT.store(effect, Ordering::Relaxed);
    }

    pub type VirtualReader = fn(data: *mut std::ffi::c_void, fetch: bool) -> Option<Vec<std::path::PathBuf>>;
    pub fn set_virtual_reader(_reader: VirtualReader) {}

    pub type DropKeeper = fn(paths: Vec<std::path::PathBuf>) -> Vec<std::path::PathBuf>;
    pub fn set_drop_keeper(_keeper: DropKeeper) {}
}

pub mod hybrid {
    use super::*;

    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(u8)]
    pub enum RendererBackend {
        Gpu = 1,
        Cpu = 2,
    }

    impl RendererBackend {
        pub fn label(self) -> &'static str {
            match self {
                Self::Gpu => "GPU",
                Self::Cpu => "CPU",
            }
        }
    }

    /// User-facing renderer selection (only GPU drawing exists on Linux; the choice is kept).
    #[derive(Copy, Clone, Debug, Eq, PartialEq)]
    #[repr(u8)]
    pub enum RendererMode {
        Auto = 0,
        Gpu = 1,
        Cpu = 2,
    }

    impl RendererMode {
        pub fn parse(s: &str) -> Option<Self> {
            match s.trim().to_ascii_lowercase().as_str() {
                "auto" => Some(Self::Auto),
                "gpu" | "hardware" | "hw" => Some(Self::Gpu),
                "cpu" | "warp" | "software" | "sw" => Some(Self::Cpu),
                _ => None,
            }
        }
    }

    static MODE: AtomicU8 = AtomicU8::new(RendererMode::Auto as u8);

    pub fn current_backend() -> Option<RendererBackend> {
        Some(RendererBackend::Gpu)
    }
    pub fn current_backend_label() -> &'static str {
        "GPU"
    }
    pub fn mode() -> RendererMode {
        match MODE.load(Ordering::Relaxed) {
            1 => RendererMode::Gpu,
            2 => RendererMode::Cpu,
            _ => RendererMode::Auto,
        }
    }
    pub fn set_mode(mode: RendererMode) {
        MODE.store(mode as u8, Ordering::Relaxed);
    }
    pub fn switch_count() -> u32 {
        0
    }

    #[derive(Copy, Clone, Debug)]
    pub struct LoadSnapshot {
        pub gpu_percent: Option<f32>,
        pub cpu_percent: Option<f32>,
        pub last_frame_ms: f32,
    }
    pub fn load_snapshot() -> LoadSnapshot {
        LoadSnapshot { gpu_percent: None, cpu_percent: None, last_frame_ms: 0.0 }
    }
    pub fn set_fast_start(_on: bool) {}
    pub fn gpu_device_ms() -> Option<u32> {
        None
    }
}
