//! The shell host outside Windows. On Windows rustyfiles can take Explorer's place as the shell
//! (desktop, taskbar, Alt+Tab switcher, Windows key); on Linux the desktop environment does that,
//! so these entry points are no-ops. The pieces the file manager itself uses (the desktop's
//! type-to-select, its preview arguments, the cover geometry) are built from the shell's own files.

pub const ARG: &str = "--shell";

/// Never the shell host on Linux.
pub fn is_host_arg(_first: Option<&str>) -> bool {
    false
}

pub fn note_host_start(_args: &[String]) {}

pub mod exits {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Exit {
        AnotherHost,
        StopMessage,
        RestartMessage,
        SwitchOff,
        SessionEnding,
        NoMonitor,
        NoIsland,
        IslandsClosed,
        Panic,
        RunReturned,
    }
    pub fn log_exit(_exit: Exit, _detail: &str) {}
    pub fn after_run() {}
    pub fn on_panic(_info: &std::panic::PanicHookInfo<'_>) {}
}

pub mod timing {
    pub fn mark(_step: &str) {}
}

pub mod probe {
    pub const ARG: &str = "--shell-probe";
    pub fn run() -> i32 {
        1
    }
}

pub mod lost_guard {
    pub fn restart_if_lost() {}
}

pub mod keylayer {
    pub fn watch_main(_cx: &mut gpui_kit::App) {}
}

pub mod switcher {
    pub const ARG: &str = "--switcher-preview";
    pub fn open_preview(_cx: &mut gpui_kit::App) -> bool {
        false
    }
}

#[path = "shell/desktop/args.rs"]
pub mod desktop_args;
#[path = "shell/desktop/typeahead.rs"]
pub mod desktop_typeahead;

pub mod desktop {
    pub use super::desktop_args as args;
    pub use super::desktop_typeahead as typeahead;

    pub fn window_open(_cx: &gpui_kit::App) -> bool {
        false
    }
    pub fn open_preview(_args: args::PreviewArgs, _cx: &mut gpui_kit::App) {
        log::warn!("the desktop preview is Windows only");
    }

    pub mod open {
        pub(crate) fn mark(_what: &str) {}
    }
}

pub mod cover {
    use rf_core::desktop::geom::Rect;

    /// A window's bounds in the toolkit's terms: logical pixels of the monitor it is on (physical / scale).
    pub fn logical_bounds(rect: Rect, scale: f32) -> (f32, f32, f32, f32) {
        let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
        (rect.left as f32 / s, rect.top as f32 / s, rect.width() as f32 / s, rect.height() as f32 / s)
    }
}
