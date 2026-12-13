//! Screen snipping draws over every monitor with Windows' own capture; it is not ported to Linux yet, so these are its
//! entry points doing nothing.

use std::time::Duration;

use gpui_kit::*;

use crate::settings::Settings;

pub const ARG: &str = "--snip";

pub fn is_arg(first: Option<&str>) -> bool {
    first == Some(ARG)
}

pub fn run_standalone(cx: &mut App) {
    log::warn!("snip: screen snipping is not available on Linux yet");
    cx.quit();
}

pub fn start_after(_wait: Duration, _cx: &mut App) {}

pub fn start(_cx: &mut App) {}

pub fn cancel(_cx: &mut App) {}

pub fn settings_cards(_p: &crate::theme::Palette, _s: &Settings) -> Vec<AnyElement> {
    Vec::new()
}
