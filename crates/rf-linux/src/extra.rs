//! Linux stand-ins for whole rf-win modules the app reaches that have no Linux version yet. Each keeps rf-win's API; what needs a
//! Windows service (Media Foundation, OCR, UI Automation, MSIX packages, Windows Terminal) reports that it is not available.

use std::path::Path;

/// Milliseconds since the desktop session started; not measured on Linux.
pub fn explorer_age_ms() -> Option<u64> {
    None
}

/// Whether `dir` has a folder in it (`None`: it could not be read).
pub fn has_subfolder(dir: &Path) -> Option<bool> {
    let rd = std::fs::read_dir(dir).ok()?;
    Some(rd.flatten().any(|e| e.file_type().is_ok_and(|t| t.is_dir())))
}

pub mod collate {
    use std::cmp::Ordering;

    /// Natural, case-insensitive order (Windows asks the system's collation; here Unicode lowercasing).
    pub fn compare_strs(a: &str, b: &str) -> Ordering {
        let (la, lb) = (a.to_lowercase(), b.to_lowercase());
        la.cmp(&lb).then_with(|| a.cmp(b))
    }

    pub fn compare_chars(a: char, b: char) -> Ordering {
        let (la, lb) = (a.to_lowercase().next().unwrap_or(a), b.to_lowercase().next().unwrap_or(b));
        la.cmp(&lb).then_with(|| a.cmp(&b))
    }
}

pub mod convert_audio {
    use std::path::{Path, PathBuf};
    use rf_convert::audio::{AudioFormat, AudioOptions};

    pub fn convert_file(
        _source: &Path,
        _format: AudioFormat,
        _options: &AudioOptions,
        _on_dest: &dyn Fn(&Path),
        _progress: &mut dyn FnMut(f32),
        _cancel: &dyn Fn() -> bool,
    ) -> anyhow::Result<Option<PathBuf>> {
        anyhow::bail!("audio conversion is not available on Linux yet")
    }
}

pub mod convert_video {
    use anyhow::Result;

    pub trait Reporter {
        fn progress(&mut self, done: f64) -> bool;
        fn note(&mut self, _what: &str) {}
    }

    pub fn run(_job: &rf_convert::video::VideoJob, _rep: &mut dyn Reporter) -> Result<()> {
        anyhow::bail!("video conversion is not available on Linux yet")
    }

    pub fn encoders_cached() -> rf_convert::Encoders {
        rf_convert::Encoders::default()
    }
}

pub mod desktop_colour {
    use std::path::Path;

    pub fn give_back(_dir: &Path) -> bool {
        false
    }
    pub fn keep(_dir: &Path, _rgb: (u8, u8, u8)) -> bool {
        false
    }
    pub fn format(rgb: (u8, u8, u8)) -> String {
        format!("{} {} {}", rgb.0, rgb.1, rgb.2)
    }
    /// The average colour of straight BGRA pixels.
    pub fn average(bgra: &[u8]) -> Option<(u8, u8, u8)> {
        let n = (bgra.len() / 4) as u64;
        if n == 0 {
            return None;
        }
        let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
        for px in bgra.chunks_exact(4) {
            b += u64::from(px[0]);
            g += u64::from(px[1]);
            r += u64::from(px[2]);
        }
        Some(((r / n) as u8, (g / n) as u8, (b / n) as u8))
    }
}

pub mod duplicates {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use crate::diskusage::DiskTree;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Phase {
        Sizes = 0,
        Starts = 1,
        Whole = 2,
        Done = 3,
    }

    #[derive(Default)]
    pub struct Progress {
        pub files_done: AtomicU64,
        pub files_total: AtomicU64,
        pub bytes_done: AtomicU64,
        pub bytes_total: AtomicU64,
    }
    impl Progress {
        pub fn phase(&self) -> Phase {
            Phase::Done
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Dup {
        pub path: PathBuf,
        pub modified: u64,
        pub links: Vec<PathBuf>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Group {
        pub size: u64,
        pub files: Vec<Dup>,
    }
    impl Group {
        pub fn wasted(&self) -> u64 {
            self.size * (self.files.len().saturating_sub(1)) as u64
        }
    }

    #[derive(Debug, Default, Clone)]
    pub struct Outcome {
        pub groups: Vec<Group>,
        pub skipped: u32,
        pub cancelled: bool,
    }

    /// The duplicate search is not ported yet: it ends at once with nothing found.
    pub struct DupScan {
        progress: Arc<Progress>,
        result: parking_lot::Mutex<Option<Outcome>>,
    }
    impl DupScan {
        pub fn start(_tree: Arc<DiskTree>, _under: u32, _min: u64) -> DupScan {
            DupScan { progress: Arc::default(), result: parking_lot::Mutex::new(Some(Outcome::default())) }
        }
        pub fn progress(&self) -> &Progress {
            &self.progress
        }
        pub fn take(&self) -> Option<Outcome> {
            self.result.lock().take()
        }
        pub fn cancel(&self) {
            let _ = self.progress.files_done.load(Ordering::Relaxed);
        }
    }

    /// Whether the file still has the size and modification time (FILETIME) it had when read.
    pub fn unchanged(path: &Path, size: u64, modified: u64) -> bool {
        use std::time::UNIX_EPOCH;
        let Ok(m) = std::fs::metadata(path) else { return false };
        let ft = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| (d.as_secs() + 11_644_473_600) * 10_000_000 + u64::from(d.subsec_nanos() / 100))
            .unwrap_or(0);
        m.len() == size && ft == modified
    }
}

pub mod folder_procs {
    use std::path::{Path, PathBuf};

    /// Processes whose program file is under `dir` (pid, program).
    pub fn running_in(dir: &Path) -> Vec<(u32, PathBuf)> {
        let Ok(rd) = std::fs::read_dir("/proc") else { return Vec::new() };
        rd.flatten()
            .filter_map(|e| {
                let pid: u32 = e.file_name().to_str()?.parse().ok()?;
                let exe = std::fs::read_link(e.path().join("exe")).ok()?;
                exe.starts_with(dir).then_some((pid, exe))
            })
            .collect()
    }

    pub fn end_in(dir: &Path, wait: std::time::Duration) -> usize {
        let procs = running_in(dir);
        for (pid, _) in &procs {
            unsafe { libc::kill(*pid as libc::pid_t, libc::SIGTERM) };
        }
        let until = std::time::Instant::now() + wait;
        while std::time::Instant::now() < until && !running_in(dir).is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        procs.len()
    }
}

pub mod holders {
    pub fn own_handles_on(_letter: char) -> Vec<String> {
        Vec::new()
    }
}

pub mod ocr {
    #[derive(Debug, Default, Clone)]
    pub struct Text {
        pub lines: Vec<String>,
    }

    #[derive(Debug, PartialEq, Eq)]
    pub enum OcrError {
        NoLanguage,
        Failed(String),
    }

    pub fn recognize_encoded(_bytes: &[u8]) -> Result<Text, OcrError> {
        Err(OcrError::Failed("text recognition is not available on Linux yet".into()))
    }
}

pub mod package {
    /// No MSIX packaging on Linux: the program is launched as it is.
    pub fn launch_path(exe: &std::path::Path) -> std::path::PathBuf {
        exe.to_path_buf()
    }
    pub fn is_packaged() -> bool {
        false
    }
    pub fn full_name() -> Option<String> {
        None
    }
    pub fn store_update_available() -> anyhow::Result<bool> {
        Ok(false)
    }
}

pub mod picker_uia {
    pub enum PickerUiaCmd {
        SetName(String),
        Accept,
        Cancel,
    }

    pub struct PickerUiaConfig {
        pub title: String,
        pub edit_label: String,
        pub ok_label: String,
        pub cancel_label: String,
        pub initial_name: String,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PickerPart {
        Name,
        Accept,
        Cancel,
    }

    pub struct PickerUiaHandle {
        _private: (),
    }
    impl PickerUiaHandle {
        pub fn set_name(&self, _name: &str) {}
        pub fn set_bounds(&self, _part: PickerPart, _rect: (i32, i32, i32, i32)) {}
    }

    /// No UI Automation on Linux (screen readers there go through AT-SPI, not wired yet).
    pub fn attach(_hwnd: isize, _cfg: PickerUiaConfig, _on_cmd: impl Fn(PickerUiaCmd) + Send + Sync + 'static) -> Option<PickerUiaHandle> {
        None
    }
}

pub mod wt_profiles {
    use crate::thumbs::Bgra;

    #[derive(Clone)]
    pub struct Profile {
        pub name: String,
        pub id: String,
        pub icon: Option<Bgra>,
    }

    /// Windows Terminal profiles: none on Linux.
    pub fn profiles(_px: u32) -> Vec<Profile> {
        Vec::new()
    }
}

