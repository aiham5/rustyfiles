//! Outside Windows there is no elevated helper: every call reports that the helper is not installed,
//! so the app falls back to doing the job as the user (or tells them it cannot).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::{Request, wire};

pub fn user_sid() -> Option<String> {
    None
}
pub fn is_elevated() -> bool {
    false
}
pub fn installed_exe() -> PathBuf {
    PathBuf::new()
}
pub fn task_exists(_sid: &str) -> bool {
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallError {
    NoTask,
    NotReached,
    WrongServer,
    NoAnswer,
}

pub fn call(_req: &Request) -> Result<String, CallError> {
    Err(CallError::NoTask)
}

#[derive(Debug)]
pub enum MftError {
    Call(CallError),
    Wire(wire::WireError),
    Cancelled,
    TimedOut,
}

pub const MFT_CLIENT_TIME_LIMIT: Duration = Duration::from_secs(20 * 60);

pub fn call_mft(
    _letter: char,
    _cancel: &AtomicBool,
    _on_link: impl FnMut(&wire::WireLink<'_>),
    _progress: impl FnMut(u64),
) -> Result<u64, MftError> {
    Err(MftError::Call(CallError::NoTask))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptResult {
    Ran(u32),
    Declined,
    NotStarted,
}

pub fn run_elevated(_helper: &Path, _args: &str) -> PromptResult {
    PromptResult::NotStarted
}
