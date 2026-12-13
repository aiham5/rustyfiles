//! The dock outside Windows. rustyfiles' dock replaces Windows' taskbar; on Linux the desktop
//! environment keeps its own panel, so the dock never runs. What the rest of the app names (its
//! settings parts and size, its look for flat panels, the line that opens a new window) is built
//! from the dock's own files where they are portable, and as no-ops where they are not.

#[path = "dock/look.rs"]
pub(crate) mod look;
#[path = "dock/panel_parts.rs"]
pub(crate) mod panel_parts;
#[path = "dock/parts.rs"]
pub(crate) mod parts;
#[path = "dock/size_pref.rs"]
pub mod size_pref;

use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::App;

/// The command-line argument that makes a process the dock (never on Linux).
pub const ARG: &str = "--dock";

pub fn restart_requested() -> bool {
    false
}

pub fn acquire() -> Option<((), UnboundedReceiver<String>)> {
    None
}

pub fn run(_messages: Option<UnboundedReceiver<String>>, _cx: &mut App) {}

pub mod control {
    use crate::settings::Settings;

    pub const APP: &str = "rustyfiles-dock";

    pub fn sync_process(_s: &Settings) {}
    pub fn stop_for_update() {}
    pub fn stop_now() -> bool {
        false
    }
    pub fn start_early(_s: &Settings) -> bool {
        false
    }
    pub fn start_if_wanted(_s: &Settings) {}
}

pub mod actions {
    /// Starts another rustyfiles with these arguments.
    pub(crate) fn run_rustyfiles(args: Vec<String>) {
        if let Ok(exe) = std::env::current_exe() {
            if let Err(e) = std::process::Command::new(exe).args(&args).spawn() {
                log::warn!("could not start rustyfiles {args:?}: {e}");
            }
        }
    }

    /// The arguments that open a new window on the folder of `path` with it selected.
    pub fn show_in_folder_args(path: &std::path::Path) -> Vec<String> {
        vec!["--select".to_string(), path.display().to_string()]
    }
}

pub mod parts_status {
    pub fn poll(_cx: &mut gpui_kit::App) {}
    pub fn cached() -> Vec<(super::parts::Part, super::parts::Why)> {
        Vec::new()
    }
}

/// Settings' dock cards: nothing to show where there is no dock.
pub mod weather_card {
    use crate::settings::Settings;
    use crate::theme::Palette;
    use gpui_kit::AnyElement;
    pub fn cards(_p: &Palette, _s: &Settings) -> Vec<AnyElement> {
        Vec::new()
    }
}
pub mod cc_card {
    use crate::settings::Settings;
    use crate::theme::Palette;
    use gpui_kit::{Div, div};
    pub(crate) fn card(_p: &Palette, _s: &Settings, _live: bool) -> Div {
        div()
    }
}
pub mod status_card {
    use crate::settings::Settings;
    use crate::theme::Palette;
    use gpui_kit::{Div, div};
    pub(crate) fn card(_p: &Palette, _s: &Settings, _live: bool) -> Div {
        div()
    }
}
pub(crate) mod size_slider {
    use crate::settings::Settings;
    use crate::theme::Palette;
    use gpui_kit::{AnyElement, App, IntoElement, div};
    pub(crate) fn control(_p: &Palette, _s: &Settings, _cx: &mut App) -> AnyElement {
        div().into_any_element()
    }
}
pub(crate) mod side_card {
    use crate::settings::Settings;
    use crate::theme::Palette;
    use gpui_kit::{AnyElement, App, IntoElement, div};
    pub(crate) fn card(_p: &Palette, _s: &Settings, _cx: &mut App) -> AnyElement {
        div().into_any_element()
    }
}
