//! Scaffolding implementations for the Linux platform layer.
//!
//! Only the minimum needed to compile `rf-app` and open a working window on
//! Linux lives here for now (`known`, `drives`, `listing`, `encoding`, `osver`,
//! `single_instance`, `handover`). Full freedesktop implementations (Trash,
//! UDisks2, inotify, `copy_file_range`, icon themes, `xdg-mime`) will replace
//! these stubs in follow-up PRs.
#![allow(dead_code, unused_variables)]

pub mod accent {
    use std::sync::atomic::{AtomicU32, Ordering};

    pub const DEFAULT_ACCENT: u32 = 0x0078D4;
    static OVERRIDE: AtomicU32 = AtomicU32::new(u32::MAX);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AccentPalette {
        pub shades: [u32; 7],
    }

    impl AccentPalette {
        pub fn light2(&self) -> u32 { self.shades[1] }
        pub fn dark1(&self) -> u32 { self.shades[4] }
        pub fn base(&self) -> u32 { self.shades[3] }
    }

    pub fn parse_palette(raw: &[u8]) -> Option<AccentPalette> {
        if raw.len() < 28 { return None; }
        let mut shades = [0u32; 7];
        for (i, chunk) in raw.chunks_exact(4).take(7).enumerate() {
            shades[i] = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        }
        Some(AccentPalette { shades })
    }

    pub fn system_palette() -> Option<AccentPalette> { Some(from_color(DEFAULT_ACCENT)) }

    pub fn set_override(color: Option<u32>) {
        OVERRIDE.store(color.unwrap_or(u32::MAX), Ordering::Relaxed);
    }

    pub fn override_color() -> Option<u32> {
        let v = OVERRIDE.load(Ordering::Relaxed);
        (v != u32::MAX).then_some(v)
    }

    pub fn palette() -> Option<AccentPalette> {
        Some(from_color(override_color().unwrap_or(DEFAULT_ACCENT)))
    }

    pub fn from_color(base: u32) -> AccentPalette {
        AccentPalette { shades: [base; 7] }
    }

    pub fn parse_hex(text: &str) -> Option<u32> {
        let s = text.trim().trim_start_matches('#');
        if s.len() != 6 { return None; }
        u32::from_str_radix(s, 16).ok()
    }

    pub fn to_hex(color: u32) -> String { format!("#{:06X}", color & 0x00FF_FFFF) }
    pub fn color() -> u32 { override_color().unwrap_or(DEFAULT_ACCENT) }
    pub fn dark_from_value(light_theme: Option<u32>) -> bool { light_theme == Some(0) }
    pub fn system_is_dark() -> bool { true }
    pub fn apps_use_dark() -> bool { true }
}

pub mod apppkg {
    use std::path::Path;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Msix, MsixBundle, Apk, Ipa, Nuget }

    #[derive(Debug, Clone, Default)]
    pub struct AppInfo {
        pub name: Option<String>,
        pub id: Option<String>,
        pub version: Option<String>,
        pub publisher: Option<String>,
        pub arch: Vec<String>,
        pub min_os: Option<String>,
        pub permissions: usize,
        pub description: Option<String>,
        pub icon_png: Option<Vec<u8>>,
    }

    pub fn icon(_bytes: &[u8], _max: u32) -> Option<crate::thumbs::Bgra> { None }
    pub fn kind_of(_path: &Path) -> Option<Kind> { None }
    pub fn info(_path: &Path) -> Option<(Kind, AppInfo)> { None }
}

pub mod apps {
    use std::path::PathBuf;

    #[derive(Debug, Clone)]
    pub struct App {
        pub name: String,
        pub id: String,
    }

    impl App {
        pub fn parsing(&self) -> String { self.id.clone() }
    }

    #[derive(Debug, Clone)]
    pub enum Direct {
        Shortcut(PathBuf),
        Packaged(String),
        Nothing,
    }

    pub fn direct_way(_id: &str, _target: Option<PathBuf>, _args: Option<String>, _shortcut: Option<PathBuf>) -> Direct {
        Direct::Nothing
    }
    pub fn direct_way_of(_app: &App) -> Direct { Direct::Nothing }
    pub fn launch_directly_for_probe(_app: &App) -> anyhow::Result<()> { anyhow::bail!("not implemented on Linux yet") }
    pub fn list() -> anyhow::Result<Vec<App>> { Ok(Vec::new()) }
    pub fn launch(_app: &App) -> anyhow::Result<()> { anyhow::bail!("not implemented on Linux yet") }
}

pub mod clipboard {
    //! Files on the clipboard: kept in this process (so copy and paste between rustyfiles windows always works) and offered to
    //! the desktop as `text/uri-list` through `wl-copy` (Wayland) or `xclip` (X11) when either is installed; files copied in
    //! another file manager are read back the same way.
    use std::io::Write;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    use crate::fileops::Transfer;

    static SEQ: AtomicU32 = AtomicU32::new(1);
    static OURS: Mutex<Option<(Vec<PathBuf>, Transfer, String)>> = Mutex::new(None);
    static PEEK: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

    fn wayland() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
    }

    fn encode(p: &std::path::Path) -> String {
        use std::os::unix::ffi::OsStrExt;
        let mut out = String::from("file://");
        for &b in p.as_os_str().as_bytes() {
            if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
                out.push(b as char);
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out
    }

    fn decode(uri: &str) -> Option<PathBuf> {
        use std::os::unix::ffi::OsStringExt;
        let rest = uri.trim().strip_prefix("file://")?;
        // `file://host/path`: only the local host is ours
        let rest = if rest.starts_with('/') { rest } else { &rest[rest.find('/')?..] };
        let b = rest.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' && i + 2 < b.len() {
                if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).ok()?, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
            out.push(b[i]);
            i += 1;
        }
        Some(PathBuf::from(std::ffi::OsString::from_vec(out)))
    }

    fn uri_list(paths: &[PathBuf]) -> String {
        paths.iter().map(|p| encode(p)).collect::<Vec<_>>().join("\r\n")
    }

    /// Hands the list to the desktop's clipboard; quietly nothing when neither tool is there.
    fn export(list: &str, kind: Transfer) {
        let gnome = format!("{}\n{}", if kind == Transfer::Move { "cut" } else { "copy" }, list.replace("\r\n", "\n"));
        let tries: Vec<(&str, Vec<&str>, String)> = if wayland() {
            vec![("wl-copy", vec!["--type", "text/uri-list"], list.to_string())]
        } else {
            vec![
                ("xclip", vec!["-selection", "clipboard", "-t", "text/uri-list", "-i"], list.to_string()),
                ("xsel", vec!["--clipboard", "--input"], gnome),
            ]
        };
        for (prog, args, text) in tries {
            let Ok(mut child) = Command::new(prog).args(&args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
            else {
                continue;
            };
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            // wl-copy and xclip stay in the background serving the selection; reap them off this thread
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return;
        }
    }

    /// The desktop clipboard's `text/uri-list`, if a tool can read it.
    fn system_list() -> Option<String> {
        let (prog, args): (&str, &[&str]) = if wayland() {
            ("wl-paste", &["--no-newline", "--type", "text/uri-list"])
        } else {
            ("xclip", &["-selection", "clipboard", "-t", "text/uri-list", "-o"])
        };
        let out = Command::new(prog).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        (!text.trim().is_empty()).then_some(text)
    }

    fn parse(text: &str) -> Vec<PathBuf> {
        text.lines().filter(|l| !l.starts_with('#')).filter_map(decode).collect()
    }

    pub fn clear(_owner: isize) -> anyhow::Result<()> {
        *OURS.lock().unwrap() = None;
        SEQ.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    pub fn sequence() -> u32 {
        SEQ.load(Ordering::SeqCst)
    }

    pub fn set_files(_owner: isize, paths: &[PathBuf], kind: Transfer) -> anyhow::Result<()> {
        let list = uri_list(paths);
        export(&list, kind);
        *OURS.lock().unwrap() = Some((paths.to_vec(), kind, list));
        *PEEK.lock().unwrap() = None;
        SEQ.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    /// Ours, or files another program put there (looked at no more than once a second: this is asked while drawing).
    pub fn has_files() -> bool {
        if OURS.lock().unwrap().is_some() {
            return true;
        }
        let mut peek = PEEK.lock().unwrap();
        if let Some((at, had)) = *peek
            && at.elapsed() < Duration::from_secs(1)
        {
            return had;
        }
        let had = system_list().is_some_and(|t| !parse(&t).is_empty());
        *peek = Some((Instant::now(), had));
        had
    }

    pub fn can_paste() -> bool {
        has_files()
    }

    pub fn get_files(_owner: isize) -> anyhow::Result<Option<(Vec<PathBuf>, Transfer)>> {
        let system = system_list();
        let ours = OURS.lock().unwrap().clone();
        match (ours, system) {
            // something else was copied since: the desktop's list wins
            (Some((_, _, list)), Some(sys)) if parse(&sys) != parse(&list) => Ok(Some((parse(&sys), Transfer::Copy))),
            (Some((paths, kind, _)), _) => Ok(Some((paths, kind))),
            (None, Some(sys)) => {
                let paths = parse(&sys);
                Ok((!paths.is_empty()).then_some((paths, Transfer::Copy)))
            }
            (None, None) => Ok(None),
        }
    }

    pub fn set_image<O>(_owner: O, _w: u32, _h: u32, _rgba: &[u8], _png: &[u8]) -> anyhow::Result<()> { Ok(()) }
    pub enum Content {
        Png(Vec<u8>),
        Rgba { w: u32, h: u32, rgba: Vec<u8> },
        Text(String),
    }
    pub fn get_content(_owner: isize) -> anyhow::Result<Option<Content>> { Ok(None) }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn names_with_spaces_and_accents_survive_the_uri_list() {
            let paths = vec![PathBuf::from("/home/a/My Files/çay #1.txt"), PathBuf::from("/tmp/plain")];
            assert_eq!(parse(&uri_list(&paths)), paths);
            assert_eq!(decode("file://localhost/tmp/x%20y"), Some(PathBuf::from("/tmp/x y")));
        }
    }
}

pub mod complete {
    use std::path::PathBuf;

    pub fn complete_dirs(_input: &str, _limit: usize, _include_hidden: bool) -> Vec<PathBuf> { Vec::new() }
    pub fn completable(p: &str) -> bool { p.starts_with('/') || p.starts_with('~') }
}

pub mod datefmt {
    use chrono::{DateTime, Local};

    pub fn short_date_time(dt: &DateTime<Local>) -> Option<String> {
        Some(dt.format("%Y-%m-%d %H:%M").to_string())
    }
    pub fn short_date(dt: &DateTime<Local>) -> Option<String> {
        Some(dt.format("%Y-%m-%d").to_string())
    }
}

pub mod design {
    use std::path::Path;

    pub const EXTENSIONS: &[&str] = &[
        "cdr", "cdrt", "ai", "eps", "epsf", "fig", "kra", "ora", "sketch", "xd", "xmind", "pdn", "pip", "pix", "procreate",
    ];
    pub fn is_design_ext(ext: &str) -> bool {
        EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    pub fn sniff(_ext: &str, _head: &[u8]) -> bool { false }
    pub fn preview(_path: &Path) -> Option<image::RgbaImage> { None }
}

pub mod dialogs {
    use std::path::{Path, PathBuf};

    pub enum Pick<'a> {
        Folder,
        File { filters: &'a [(&'a str, &'a str)] },
        Save { filters: &'a [(&'a str, &'a str)], default_name: &'a str },
    }

    pub fn pick(_owner: isize, _title: &str, _kind: Pick<'_>) -> Option<PathBuf> { None }
    pub fn starts_with_windows() -> bool { false }
    pub fn starts_with_windows_as(_name: &str) -> bool { false }
    pub fn set_start_with_windows(_exe: &Path, _on: bool) -> anyhow::Result<()> { Ok(()) }
    pub fn set_sign_in_task(_exe: &Path, _on: bool) -> std::io::Result<()> { Ok(()) }
    pub fn set_start_with_windows_as(_name: &str, _exe: &Path, _args: &[&str], _on: bool) -> anyhow::Result<()> { Ok(()) }
}

pub mod diskusage {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Metric { Logical, OnDisk }

    #[derive(Default)]
    pub struct Progress {
        pub entries: AtomicU64,
        pub bytes: AtomicU64,
    }

    pub struct DiskTree {
        root: PathBuf,
    }

    impl DiskTree {
        pub fn build(root: &Path, _cancel: &AtomicBool, _progress: &Progress) -> DiskTree {
            DiskTree { root: root.to_path_buf() }
        }
        pub fn root_path(&self) -> &Path { &self.root }
        pub fn len(&self) -> usize { 0 }
        pub fn is_empty(&self) -> bool { true }
        pub fn cancelled(&self) -> bool { false }
        pub fn skipped(&self) -> u32 { 0 }
        pub fn memory(&self) -> usize { 0 }
        pub fn name(&self, _i: u32) -> &str { "" }
        pub fn is_dir(&self, _i: u32) -> bool { false }
        pub fn parent(&self, _i: u32) -> Option<u32> { None }
        pub fn size(&self, _i: u32) -> u64 { 0 }
        pub fn allocated(&self, _i: u32) -> u64 { 0 }
        pub fn weight(&self, _i: u32, _m: Metric) -> u64 { 0 }
        pub fn files(&self, _i: u32) -> u32 { 0 }
        pub fn children(&self, _i: u32) -> std::ops::Range<u32> { 0..0 }
        pub fn sorted_children(&self, _i: u32, _m: Metric) -> Vec<u32> { Vec::new() }
        pub fn path(&self, _i: u32) -> PathBuf { self.root.clone() }
        pub fn find(&self, _path: &Path) -> Option<u32> { None }
    }

    pub struct DiskScan {
        root: PathBuf,
        done: std::sync::atomic::AtomicBool,
    }

    impl DiskScan {
        pub fn start(root: PathBuf) -> DiskScan {
            DiskScan { root, done: std::sync::atomic::AtomicBool::new(false) }
        }
        pub fn progress(&self) -> (u64, u64) { (0, 0) }
        pub fn take(&self) -> Option<DiskTree> {
            if !self.done.swap(true, std::sync::atomic::Ordering::Relaxed) {
                Some(DiskTree { root: self.root.clone() })
            } else {
                None
            }
        }
        pub fn cancel(&self) {}
        /// rf-win tries a fast reader first (the NTFS table); there is none here, so this is [`DiskScan::start`].
        pub fn start_with(
            root: PathBuf,
            _fast: impl FnOnce(&Path, &AtomicBool, &Progress) -> Option<DiskTree> + Send + 'static,
        ) -> DiskScan {
            DiskScan::start(root)
        }
    }
    pub fn mft_volume(_path: &std::path::Path) -> Option<char> { None }
}

pub mod docs {
    use std::path::Path;

    pub mod binary {}

    pub enum Doc {
        Markdown(String),
        Html(String),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Docx, Xlsx, Pptx, Odf, Rtf, Html, Sqlite, Minidump, Prefetch }

    pub type Tr<'a> = &'a dyn Fn(&'static str) -> String;

    pub fn kind_of(_ext: &str, _head: &[u8]) -> Option<Kind> { None }
    pub fn read(_path: &Path, _kind: Kind, _tr: Tr) -> anyhow::Result<Doc> {
        anyhow::bail!("document preview not implemented on Linux yet")
    }
}

pub mod drives {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    static HIDDEN_MASK: AtomicU32 = AtomicU32::new(0);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DriveKind { Fixed, Removable, Network, Optical, RamDisk, Unknown }

    #[derive(Debug, Clone)]
    pub struct Drive {
        pub root: PathBuf,
        pub letter: char,
        pub label: String,
        pub kind: DriveKind,
        pub total: u64,
        pub free: u64,
        pub fs: String,
        pub external: bool,
        pub no_media: bool,
    }

    impl Drive {
        pub fn display_name(&self) -> String {
            if self.label.is_empty() {
                self.root.display().to_string()
            } else {
                self.label.clone()
            }
        }
        pub fn used_fraction(&self) -> f32 {
            if self.total == 0 { return 0.0; }
            (self.total.saturating_sub(self.free) as f64 / self.total as f64) as f32
        }
    }

    pub fn letter_bit(letter: char) -> Option<u32> {
        let up = letter.to_ascii_uppercase();
        if up.is_ascii_uppercase() { Some(1u32 << (up as u32 - 'A' as u32)) } else { None }
    }
    pub fn mask_of_letters<S: AsRef<str>>(letters: &[S]) -> u32 {
        letters.iter().filter_map(|s| s.as_ref().chars().next().and_then(letter_bit)).fold(0, |a, b| a | b)
    }
    pub fn letters_of_mask(mask: u32) -> Vec<char> {
        (0..26).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i) as char).collect()
    }
    pub fn set_hidden(mask: u32) { HIDDEN_MASK.store(mask, Ordering::Relaxed); }
    pub fn hidden() -> u32 { HIDDEN_MASK.load(Ordering::Relaxed) }
    pub fn policy_hidden() -> u32 { 0 }
    pub fn visible_drives() -> Vec<Drive> { list_drives() }
    pub fn letter_present(letter: char) -> bool { list_drives().iter().any(|d| d.letter == letter) }

    /// File systems that are never shown as drives (kernel and container pseudo file systems).
    const PSEUDO: &[&str] = &[
        "proc", "sysfs", "devtmpfs", "devpts", "tmpfs", "securityfs", "cgroup", "cgroup2", "pstore", "bpf", "debugfs", "tracefs",
        "configfs", "fusectl", "mqueue", "hugetlbfs", "autofs", "binfmt_misc", "efivarfs", "ramfs", "rpc_pipefs", "nsfs", "overlay",
        "squashfs", "fuse.portal", "fuse.gvfsd-fuse", "selinuxfs", "zram",
    ];
    const NETWORK: &[&str] = &["nfs", "nfs4", "cifs", "smb3", "smbfs", "fuse.sshfs", "sshfs", "9p", "fuse.rclone", "davfs", "fuse.davfs2"];

    /// Undoes the octal escapes of /proc/self/mountinfo (`\040` is a space).
    fn unescape(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'\\' && i + 3 < b.len() && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
                out.push((b[i + 1] - b'0') * 64 + (b[i + 2] - b'0') * 8 + (b[i + 3] - b'0'));
                i += 4;
            } else {
                out.push(b[i]);
                i += 1;
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    /// A stable stand-in for a drive letter: one character of Unicode's private use area per mount point (never a real letter, so
    /// Windows' letter masks leave it alone).
    fn letter_for(root: &Path) -> char {
        if root == Path::new("/") {
            return '/';
        }
        let h = root.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &c| (h ^ u64::from(c)).wrapping_mul(0x100_0000_01b3));
        char::from_u32(0xE000 + (h % 6000) as u32).unwrap_or('?')
    }

    fn space(root: &Path) -> (u64, u64) {
        use std::os::unix::ffi::OsStrExt;
        let Ok(c) = std::ffi::CString::new(root.as_os_str().as_bytes()) else { return (0, 0) };
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
            return (0, 0);
        }
        let f = st.f_frsize as u64;
        (st.f_blocks as u64 * f, st.f_bavail as u64 * f)
    }

    /// The labels of block devices (/dev/disk/by-label), by their device path.
    fn labels() -> std::collections::HashMap<PathBuf, String> {
        let mut out = std::collections::HashMap::new();
        if let Ok(rd) = std::fs::read_dir("/dev/disk/by-label") {
            for e in rd.flatten() {
                if let Ok(dev) = std::fs::canonicalize(e.path()) {
                    out.insert(dev, unescape(&e.file_name().to_string_lossy().replace("\\x20", " ")));
                }
            }
        }
        out
    }

    /// Whether a block device (/dev/sdb1) sits on a removable disk or on USB.
    fn removable_dev(dev: &Path) -> bool {
        let Some(name) = dev.file_name().and_then(|n| n.to_str()) else { return false };
        let Ok(sys) = std::fs::canonicalize(format!("/sys/class/block/{name}")) else { return false };
        // a partition's disk is its parent folder in /sys
        let disk = if sys.join("partition").exists() { sys.parent().map(Path::to_path_buf).unwrap_or(sys.clone()) } else { sys.clone() };
        std::fs::read_to_string(disk.join("removable")).is_ok_and(|r| r.trim() == "1") || disk.to_string_lossy().contains("/usb")
    }

    /// The mounted file systems a person would call drives: the root, /home and /boot when separate, disks mounted under /run/media,
    /// /media and /mnt, and network shares. Read from /proc/self/mountinfo, sizes from statvfs.
    pub fn list_drives() -> Vec<Drive> {
        let Ok(info) = std::fs::read_to_string("/proc/self/mountinfo") else {
            return vec![root_only()];
        };
        let labels = labels();
        let mut out: Vec<Drive> = Vec::new();
        for line in info.lines() {
            // id parent major:minor root mountpoint options [optional...] - fstype source superoptions
            let Some((left, right)) = line.split_once(" - ") else { continue };
            let l: Vec<&str> = left.split(' ').collect();
            let r: Vec<&str> = right.split(' ').collect();
            if l.len() < 5 || r.len() < 2 {
                continue;
            }
            let (mount, fs, source) = (unescape(l[4]), r[0].to_string(), unescape(r[1]));
            // (l[3], the mount's root inside its file system, is not looked at: btrfs subvolumes, as CachyOS installs them, mount `/@`)
            if PSEUDO.contains(&fs.as_str()) {
                continue;
            }
            let network = NETWORK.contains(&fs.as_str());
            let shown = mount == "/"
                || mount == "/home"
                || mount.starts_with("/run/media/")
                || mount.starts_with("/media/")
                || mount.starts_with("/mnt/")
                || network;
            if !shown || out.iter().any(|d| d.root == Path::new(&mount)) {
                continue;
            }
            let root = PathBuf::from(&mount);
            let dev = PathBuf::from(&source);
            let removable = !network && (mount.starts_with("/run/media/") || mount.starts_with("/media/") || removable_dev(&dev));
            let optical = matches!(fs.as_str(), "iso9660" | "udf");
            let (total, free) = space(&root);
            let label = std::fs::canonicalize(&dev).ok().and_then(|d| labels.get(&d).cloned()).unwrap_or_else(|| match mount.as_str() {
                "/" => "File System".to_string(),
                "/home" => "Home".to_string(),
                _ => root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| mount.clone()),
            });
            out.push(Drive {
                letter: letter_for(&root),
                root,
                label,
                kind: if network {
                    DriveKind::Network
                } else if optical {
                    DriveKind::Optical
                } else if removable {
                    DriveKind::Removable
                } else {
                    DriveKind::Fixed
                },
                total,
                free,
                fs,
                external: removable,
                no_media: false,
            });
        }
        if !out.iter().any(|d| d.root == Path::new("/")) {
            out.insert(0, root_only());
        }
        out
    }

    fn root_only() -> Drive {
        let root = PathBuf::from("/");
        let (total, free) = space(&root);
        Drive { root, letter: '/', label: "File System".into(), kind: DriveKind::Fixed, total, free, fs: String::new(), external: false, no_media: false }
    }

    pub fn share_label(_share: &str) -> Option<String> { None }
    pub fn mapped_label(_share: &str) -> Option<String> { None }
    pub fn set_mapped_label(_share: &str, _label: &str) -> std::io::Result<()> { Ok(()) }
    pub fn share_of(_letter: char) -> Option<String> { None }
    pub fn mapped_drives() -> Vec<(char, String)> { Vec::new() }
    pub fn is_network_path(_p: &Path) -> bool { false }
    pub fn external_bus(_letter: char) -> bool { false }
    pub fn is_removable(_path: &Path) -> bool { false }
    pub fn slow_to_read(_path: &Path) -> bool { false }
    pub fn drive_mask() -> u32 { 0 }
    pub fn seek_penalty(_path: &Path) -> Option<bool> { None }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Bus { Nvme, Sata, Usb, Sd, Raid, Spaces, Scsi, Virtual, Other(u32) }

    #[derive(Debug, Clone, Default)]
    pub struct DiskInfo {
        pub bus: Option<Bus>,
        pub model: Option<String>,
        pub seek_penalty: Option<bool>,
        pub removable: bool,
        pub host_memory_buffer_kib: Option<(u32, u32)>,
    }

    impl DiskInfo {
        pub fn dramless(&self) -> Option<bool> { None }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub enum DiskKind { Hdd, SataSsd, NvmeSsd, DramlessSsd, UsbStick, Network, Unknown }

    impl DiskKind {
        pub const CHOICES: [DiskKind; 6] = [
            DiskKind::Hdd, DiskKind::SataSsd, DiskKind::NvmeSsd, DiskKind::DramlessSsd, DiskKind::UsbStick, DiskKind::Network,
        ];
    }

    pub fn disk_info(_path: &Path) -> DiskInfo { DiskInfo::default() }
    pub fn disk_kind(_path: &Path) -> DiskKind { DiskKind::Unknown }
    pub fn kind_from(_i: &DiskInfo) -> DiskKind { DiskKind::Unknown }
}

pub mod editors {
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone)]
    pub struct Editor {
        pub name: &'static str,
        pub exe: PathBuf,
    }

    pub fn peek() -> (Vec<Editor>, bool) { (Vec::new(), true) }
    pub fn refresh() -> bool { false }
    pub fn installed() -> Vec<Editor> { Vec::new() }
    pub fn name_of(list: &[Editor], exe: &Path) -> Option<&'static str> {
        list.iter().find(|e| e.exe == exe).map(|e| e.name)
    }
    pub fn registered_program(_name: &str, _verb: &str) -> Option<std::path::PathBuf> { None }
}

pub mod elf {
    use std::path::Path;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Unknown, Relocatable, Executable, Shared, Core }

    #[derive(Debug, Clone)]
    pub struct ElfInfo {
        pub bits: u8,
        pub little_endian: bool,
        pub machine: String,
        pub kind: Kind,
        pub os: Option<&'static str>,
        pub interpreter: Option<String>,
        pub soname: Option<String>,
        pub needed: Vec<String>,
    }

    pub fn is_elf(_path: &Path) -> bool { false }
    pub fn info(_path: &Path) -> Option<ElfInfo> { None }
    pub fn parse(_b: &[u8]) -> Option<ElfInfo> { None }
}

pub mod encoding {
    pub fn legacy_ansi_codepage() -> u32 { 65001 }
    pub fn decode_text(raw: &[u8]) -> String { String::from_utf8_lossy(raw).into_owned() }
    pub fn user_locale_is_turkish() -> bool {
        ["LC_ALL", "LC_COLLATE", "LANG"]
            .iter()
            .filter_map(|k| std::env::var(k).ok())
            .find(|v| !v.is_empty())
            .is_some_and(|v| v.to_ascii_lowercase().starts_with("tr"))
    }
}

pub mod fastcopy {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::SystemTime;
    use crate::drives::DiskKind;
    use crate::fileops::{Tracker, Transfer};

    pub static DROP_WSL_ZONE: AtomicBool = AtomicBool::new(false);
    pub const NOT_VERIFIED: &str = "Unverified files";
    pub const VERIFYING: &str = "Verifying…";

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Verify { Off, Quick, Full }

    #[derive(Debug, Clone)]
    pub struct Conflict {
        pub src: PathBuf,
        pub dst: PathBuf,
        pub src_dir: bool,
        pub dst_dir: bool,
        pub src_size: u64,
        pub dst_size: u64,
        pub src_time: Option<SystemTime>,
        pub dst_time: Option<SystemTime>,
    }

    impl Conflict {
        pub fn mismatched(&self) -> bool { self.src_dir != self.dst_dir }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Resolve { Replace, Skip, KeepBoth, As(String) }

    #[derive(Debug, Clone, Default)]
    pub struct Outcome {
        pub undo: Vec<(PathBuf, PathBuf)>,
        pub failed: Vec<(PathBuf, PathBuf)>,
        pub whole: Vec<PathBuf>,
    }

    #[derive(Debug, Clone)]
    pub struct Interrupted {
        pub journal: PathBuf,
        pub kind: Transfer,
        pub verify: Verify,
        pub sources: Vec<PathBuf>,
        pub dest: PathBuf,
        pub files: usize,
        pub done: usize,
    }

    pub fn on_wsl(_p: &Path) -> bool { false }
    pub fn set_journal_dir(_dir: PathBuf) {}
    pub fn interrupted() -> Vec<Interrupted> { Vec::new() }
    pub fn discard(_journal: &Path) {}
    pub fn resume(_journal: &Path, _tracker: Arc<Tracker>) -> anyhow::Result<bool> { Ok(false) }
    pub fn set_disk_overrides(_list: Vec<(String, DiskKind)>) {}
    pub fn kind_for(_p: &Path) -> DiskKind { DiskKind::Unknown }
    pub fn threads_for_kind(_kind: DiskKind, _cores: usize) -> usize { 1 }
    pub fn copy(_sources: &[PathBuf], _dest_dir: &Path, _tracker: &Tracker, _threads: usize) -> Outcome {
        Outcome::default()
    }
    pub fn transfer(kind: Transfer, sources: &[PathBuf], dest_dir: &Path, tracker: Arc<Tracker>) -> anyhow::Result<bool> {
        crate::engine::transfer(kind, sources, dest_dir, &tracker)
    }
}

pub mod fastdelete {
    use std::path::PathBuf;
    use std::sync::Arc;
    use crate::fileops::Tracker;

    pub fn delete_permanent(paths: &[PathBuf], tracker: Arc<Tracker>, _threads: usize) -> anyhow::Result<bool> {
        crate::engine::delete(paths, true, &tracker)
    }
    pub fn delete_without_shell(paths: &[PathBuf], tracker: Arc<Tracker>, _threads: usize) -> anyhow::Result<bool> {
        crate::engine::delete(paths, true, &tracker)
    }
    pub fn remove_verified(_files: &[PathBuf], _dirs: &[PathBuf]) -> bool { false }
    pub fn threads_for(_paths: &[PathBuf]) -> usize { 1 }
}

pub mod fastrecycle {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use crate::fileops::Tracker;

    pub fn info_bytes(_size: u64, _deleted: u64, _original: &str) -> Vec<u8> { Vec::new() }
    pub fn bin_names(_item: &Path, _six: &str) -> (String, String) { (String::new(), String::new()) }
    /// Into the trash; returns what could not go there (left for the caller's slower path, which reports it).
    pub fn recycle(paths: &[PathBuf], tracker: &Arc<Tracker>) -> Vec<PathBuf> {
        let mut rest = Vec::new();
        for p in paths {
            if tracker.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                rest.push(p.clone());
                continue;
            }
            match crate::trash::trash(p) {
                Ok(bin) => tracker.results.lock().unwrap_or_else(|e| e.into_inner()).push((p.clone(), bin)),
                Err(_) => rest.push(p.clone()),
            }
        }
        rest
    }
    pub fn bin_refuses_any(_paths: &[std::path::PathBuf]) -> bool { false }
}

pub mod fileactions {
    use std::path::{Path, PathBuf};

    pub fn is_image(p: &Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp" | "gif")
        })
    }
    pub fn is_font(p: &Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "woff" | "woff2")
        })
    }
    pub fn is_runnable(_p: &Path) -> bool { false }
    pub fn is_msi(_p: &Path) -> bool { false }
    pub fn is_disk_image(p: &Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("iso"))
    }
    pub fn has_verb(_p: &Path, _verb: &str) -> bool { false }
    pub fn has_drop_handler(_p: &Path) -> bool { false }
    pub fn set_wallpaper(_path: &Path) -> anyhow::Result<()> { anyhow::bail!("not implemented on Linux yet") }
    pub fn install_font_for_user(_path: &Path) -> anyhow::Result<PathBuf> { anyhow::bail!("not implemented on Linux yet") }
}

pub mod fileinfo {
    use std::path::Path;

    pub const ARCHIVE: u32 = 0x20;
    pub const NOT_INDEXED: u32 = 0x2000;
    pub const COMPRESSED: u32 = 0x800;
    pub const ENCRYPTED: u32 = 0x4000;

    #[derive(Debug, Clone, Default)]
    pub struct Info {
        pub is_dir: bool,
        pub size: u64,
        pub size_on_disk: Option<u64>,
        pub created_ms: i64,
        pub modified_ms: i64,
        pub accessed_ms: i64,
        pub attrs: u32,
        pub opens_with: Option<String>,
    }

    pub fn info(path: &Path) -> std::io::Result<Info> {
        let meta = std::fs::symlink_metadata(path)?;
        Ok(Info {
            is_dir: meta.is_dir(),
            size: if meta.is_dir() { 0 } else { meta.len() },
            ..Default::default()
        })
    }
    pub fn size_on_disk(_path: &Path) -> Option<u64> { None }
    pub fn opens_with(_path: &Path) -> Option<String> { None }
    pub fn zone_blocked(_path: &Path) -> bool { false }
    pub fn streams(_path: &Path) -> Vec<(String, u64)> { Vec::new() }
    pub fn mark_downloaded(_path: &Path, _from: &str) -> std::io::Result<()> { Ok(()) }
    pub fn unblock(_path: &Path) -> std::io::Result<()> { Ok(()) }
    pub fn set_flags(_path: &Path, _readonly: Option<bool>, _hidden: Option<bool>) -> std::io::Result<()> { Ok(()) }
    pub fn set_attrs(_path: &Path, _set: u32, _clear: u32) -> std::io::Result<()> { Ok(()) }
    pub fn set_attrs_tree(_dir: &Path, _set: u32, _clear: u32, _cancel: &dyn Fn() -> bool) -> std::io::Result<usize> { Ok(0) }
    pub fn set_compressed(_path: &Path, _on: bool) -> std::io::Result<()> { Ok(()) }
    pub fn set_encrypted(_path: &Path, _on: bool) -> std::io::Result<()> { Ok(()) }
    pub fn volume_caps(_path: &Path) -> (bool, bool) { (false, false) }
    pub fn share_of(_dir: &Path) -> Option<String> { None }
}

pub mod fileops {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Transfer { Copy, Move }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Held { Delete, Move }

    #[derive(Debug)]
    pub struct InUse;
    impl std::fmt::Display for InUse {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("file is in use")
        }
    }
    impl std::error::Error for InUse {}

    #[derive(Default)]
    pub struct ByteProgress {
        done: AtomicU64,
        total: AtomicU64,
    }

    impl ByteProgress {
        pub fn set(&self, done: u64, total: u64) {
            self.done.store(done, Ordering::Relaxed);
            self.total.store(total, Ordering::Relaxed);
        }
        pub fn get(&self) -> (u64, u64) {
            (self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed))
        }
    }

    pub struct Tracker {
        pub bytes: Arc<ByteProgress>,
        pub on_progress: Box<dyn Fn(u32, u32, Option<String>) + Send + Sync>,
        pub cancel: Arc<AtomicBool>,
        pub results: Mutex<Vec<(PathBuf, PathBuf)>>,
        pub paused: Arc<AtomicBool>,
        pub limit: AtomicU64,
        pub verify: AtomicU8,
        pub ask: Option<Box<dyn Fn(&[crate::fastcopy::Conflict]) -> Option<Vec<crate::fastcopy::Resolve>> + Send + Sync>>,
        pub failures: Mutex<Vec<(i32, Option<PathBuf>)>>,
        pub in_use: Option<Box<dyn Fn(&[PathBuf], Held) -> bool + Send + Sync>>,
        pub retitle: Option<Box<dyn Fn(String) + Send + Sync>>,
    }

    impl Tracker {
        pub fn set_verify(&self, v: crate::fastcopy::Verify) {
            let n = match v {
                crate::fastcopy::Verify::Off => 0,
                crate::fastcopy::Verify::Quick => 1,
                crate::fastcopy::Verify::Full => 2,
            };
            self.verify.store(n, Ordering::Relaxed);
        }
        pub fn verify_mode(&self) -> crate::fastcopy::Verify {
            match self.verify.load(Ordering::Relaxed) {
                1 => crate::fastcopy::Verify::Quick,
                2 => crate::fastcopy::Verify::Full,
                _ => crate::fastcopy::Verify::Off,
            }
        }
        pub fn new(on_progress: Box<dyn Fn(u32, u32, Option<String>) + Send + Sync>, cancel: Arc<AtomicBool>) -> Self {
            Self {
                bytes: Arc::new(ByteProgress::default()),
                on_progress,
                cancel,
                results: Mutex::new(Vec::new()),
                paused: Arc::new(AtomicBool::new(false)),
                limit: AtomicU64::new(0),
                verify: AtomicU8::new(0),
                ask: None,
                failures: Mutex::new(Vec::new()),
                in_use: None,
                retitle: None,
            }
        }
    }

    pub fn set_dialog_owner(_hwnd: isize) {}
    pub fn shell_copy(sources: &[PathBuf], dest_dir: &Path, _flags: u32) -> anyhow::Result<()> {
        crate::engine::transfer(Transfer::Copy, sources, dest_dir, &crate::engine::quiet_tracker()).map(|_| ())
    }
    pub fn transfer(kind: Transfer, sources: &[PathBuf], dest_dir: &Path) -> anyhow::Result<bool> {
        crate::engine::transfer(kind, sources, dest_dir, &crate::engine::quiet_tracker())
    }
    pub fn transfer_tracked(kind: Transfer, sources: &[PathBuf], dest_dir: &Path, tracker: Arc<Tracker>) -> anyhow::Result<bool> {
        crate::engine::transfer(kind, sources, dest_dir, &tracker)
    }
    pub fn delete(paths: &[PathBuf], permanent: bool) -> anyhow::Result<bool> {
        crate::engine::delete(paths, permanent, &crate::engine::quiet_tracker())
    }
    pub fn delete_tracked(paths: &[PathBuf], permanent: bool, tracker: Arc<Tracker>) -> anyhow::Result<bool> {
        crate::engine::delete(paths, permanent, &tracker)
    }
    /// Renames in place. A name taken by another item is refused; a change of case alone is allowed.
    pub fn rename(path: &Path, new_name: &str) -> anyhow::Result<bool> {
        anyhow::ensure!(!new_name.is_empty() && !new_name.contains('/') && new_name != "." && new_name != "..", "\"{new_name}\" is not a valid name");
        let target = path.parent().map(|p| p.join(new_name)).unwrap_or_else(|| PathBuf::from(new_name));
        if target == path {
            return Ok(true);
        }
        match rename_no_replace(path, &target) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => anyhow::bail!("{} already exists", target.display()),
            Err(e) => Err(anyhow::anyhow!("{}: {e}", path.display())),
        }
    }
    pub fn rename_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let src = CString::new(from.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "source path contains NUL byte"))?;
        let dst = CString::new(to.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "destination path contains NUL byte"))?;
        let rc = unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                libc::AT_FDCWD,
                src.as_ptr(),
                libc::AT_FDCWD,
                dst.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    pub fn unique_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
        let base = if ext.is_empty() { stem.to_string() } else { format!("{stem}.{ext}") };
        let first = dir.join(&base);
        if !first.exists() { return first; }
        for n in 2..=9999 {
            let name = if ext.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{ext}") };
            let p = dir.join(name);
            if !p.exists() { return p; }
        }
        first
    }
    pub fn new_folder(dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
        let p = unique_name(dir, name, "");
        std::fs::create_dir(&p)?;
        Ok(p)
    }
    pub fn new_text_file(dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
        let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
        let p = unique_name(dir, stem, ext);
        std::fs::write(&p, b"")?;
        Ok(p)
    }
    #[derive(Debug, Clone)]
    pub struct HeldSkipped {
        pub held: Held,
        pub left: Vec<std::path::PathBuf>,
    }
    impl std::fmt::Display for HeldSkipped {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let verb = if self.held == Held::Delete { "deleted" } else { "moved" };
            write!(f, "{} item(s) skipped because another program has them open; the rest was {verb}", self.left.len())
        }
    }
    impl std::error::Error for HeldSkipped {}
    /// Explorer's namespace folders take a new folder through the shell; there are none here.
    pub fn new_folder_in_shell(_parsing: &str, _name: &str) -> anyhow::Result<bool> { Ok(false) }
}

pub mod foldersize {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, OnceLock};

    pub use crate::hash::Cancelled;
    pub const PERSIST_LIMIT: usize = 20_000;

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct FolderSize {
        pub bytes: u64,
        pub files: u64,
        pub dirs: u64,
        pub allocated: Option<u64>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SizeState {
        Partial(u64),
        Provisional(FolderSize),
        Done(FolderSize),
    }

    pub struct SizeBatch {
        count: usize,
    }

    impl SizeBatch {
        pub fn start(dirs: Vec<PathBuf>) -> Arc<Self> { Arc::new(Self { count: dirs.len() }) }
        pub fn len(&self) -> usize { self.count }
        pub fn is_empty(&self) -> bool { self.count == 0 }
        pub fn state(&self, _i: usize) -> SizeState { SizeState::Done(FolderSize::default()) }
        pub fn totals(&self, _i: usize) -> FolderSize { FolderSize::default() }
        pub fn finished(&self) -> bool { true }
        pub fn cancel(&self) {}
    }

    pub fn folder_size(
        _dir: &Path,
        _cancel: &dyn Fn() -> bool,
        _on_progress: &mut dyn FnMut(&FolderSize),
    ) -> anyhow::Result<FolderSize> {
        Ok(FolderSize::default())
    }

    pub struct FolderSizeCache;

    impl FolderSizeCache {
        pub fn new(_capacity: usize) -> Self { Self }
        pub fn get(&self, _dir: &Path) -> Option<FolderSize> { None }
        pub fn provisional(&self, _dir: &Path) -> Option<FolderSize> { None }
        pub fn insert(&self, _dir: &Path, _size: FolderSize) {}
        pub fn invalidate(&self, _dir: &Path) {}
        pub fn invalidate_up(&self, _dir: &Path) {}
        pub fn clear(&self) {}
        pub fn get_or_compute(
            &self,
            _dir: &Path,
            _cancel: &dyn Fn() -> bool,
            _on_progress: &mut dyn FnMut(&FolderSize),
        ) -> anyhow::Result<FolderSize> {
            Ok(FolderSize::default())
        }
        pub fn save_to(&self, _path: &Path, _limit: usize) -> std::io::Result<()> { Ok(()) }
        pub fn load_from(&self, _path: &Path) -> usize { 0 }
        pub fn persist(&'static self, _path: PathBuf) {}
    }

    pub fn shared_cache() -> &'static FolderSizeCache {
        static CACHE: OnceLock<FolderSizeCache> = OnceLock::new();
        CACHE.get_or_init(|| FolderSizeCache)
    }
}

pub mod git {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use anyhow::Result;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum FileState { Modified, Added, Deleted, Renamed, Untracked, Ignored, Conflicted }

    impl FileState {
        pub fn label(self) -> &'static str {
            match self {
                Self::Modified => "M",
                Self::Added => "A",
                Self::Deleted => "D",
                Self::Renamed => "R",
                Self::Untracked => "?",
                Self::Ignored => "!",
                Self::Conflicted => "U",
            }
        }
    }

    #[derive(Debug, Clone, Default)]
    pub struct GitStatus {
        pub root: PathBuf,
        pub branch: String,
        pub ahead: u32,
        pub behind: u32,
        pub files: HashMap<PathBuf, FileState>,
        pub dirs: HashMap<PathBuf, FileState>,
    }

    impl GitStatus {
        pub fn reindex(&mut self) {}
        pub fn is_clean(&self) -> bool { self.files.is_empty() }
    }

    #[derive(Debug, Clone)]
    pub struct Branch {
        pub name: String,
        pub is_remote: bool,
        pub is_head: bool,
        pub upstream: Option<String>,
        pub ahead: u32,
        pub behind: u32,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CheckoutMode { Normal, Stash, Discard }

    #[derive(Debug, Clone)]
    pub struct Commit {
        pub sha: String,
        pub message: String,
        pub author: String,
        pub time_ms: i64,
    }

    pub fn repo_root(_dir: &Path) -> Option<PathBuf> { None }
    pub fn status(_repo_root: &Path) -> Result<GitStatus> { anyhow::bail!("git not wired on Linux yet") }
    pub fn parse_porcelain_v2(root: &Path, _raw: &[u8]) -> GitStatus {
        GitStatus { root: root.to_path_buf(), ..Default::default() }
    }
    pub fn state_for_child(_status: &GitStatus, _dir: &Path, _name: &str) -> Option<FileState> { None }
    pub fn states_in(_status: &GitStatus, _dir: &Path) -> Vec<FileState> { Vec::new() }
    pub fn branches(_root: &Path) -> Result<Vec<Branch>> { Ok(Vec::new()) }
    pub fn checkout(_root: &Path, _branch: &str, _mode: CheckoutMode) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn is_valid_branch_name(name: &str) -> bool { !name.is_empty() && !name.contains(' ') }
    pub fn create_branch(_root: &Path, _name: &str, _from: Option<&str>, _checkout: bool) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn delete_branch(_root: &Path, _name: &str, _force: bool) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn fetch(_root: &Path, _on_progress: &mut dyn FnMut(&str)) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn pull(_root: &Path, _on_progress: &mut dyn FnMut(&str)) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn push(_root: &Path, _on_progress: &mut dyn FnMut(&str)) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn sync(_root: &Path, _on_progress: &mut dyn FnMut(&str)) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn remote_url(_root: &Path) -> Option<String> { None }
    pub fn connect_remote(_root: &Path, _url: &str) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn has_changes(_root: &Path) -> bool { false }
    pub fn commit_all(_root: &Path, _message: &str) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn init(_dir: &Path) -> Result<()> { anyhow::bail!("not implemented") }
    pub fn clone(_url: &str, _dest_parent: &Path, _on_progress: &mut dyn FnMut(&str)) -> Result<PathBuf> { anyhow::bail!("not implemented") }
    pub fn last_commit(_root: &Path, _path: Option<&Path>) -> Option<Commit> { None }
    pub fn last_commits_of_children(_root: &Path, _dir: &Path, _names: &[String], _max_commits: usize) -> HashMap<String, Commit> {
        HashMap::new()
    }
}

pub mod git_program {
    pub fn set(_program: &str) {}
    pub fn peek(_setting: &str) -> (Option<Option<String>>, bool) { (Some(None), true) }
    pub fn refresh(_setting: &str) -> bool { false }
    pub fn forget(_setting: &str) {}
}

pub mod handover {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use crate::single_instance::{InstanceGuard, Role};

    pub struct Limits {
        pub connect: Duration,
        pub stall: Duration,
        pub exit_wait: Duration,
    }

    pub const LIMITS: Limits = Limits {
        connect: Duration::from_secs(2),
        stall: Duration::from_secs(5),
        exit_wait: Duration::from_secs(5),
    };

    pub struct Gate {
        leaving: AtomicBool,
    }

    impl Gate {
        pub const fn new() -> Gate { Gate { leaving: AtomicBool::new(false) } }
        pub fn admit(&self) -> bool { !self.leaving.load(Ordering::Relaxed) }
        pub fn finished(&self) -> bool { false }
        pub fn try_leave(&self) -> bool {
            self.leaving.store(true, Ordering::Relaxed);
            true
        }
        pub fn leave_now(&self) { self.leaving.store(true, Ordering::Relaxed); }
        pub fn is_leaving(&self) -> bool { self.leaving.load(Ordering::Relaxed) }
        pub fn stay(&self) { self.leaving.store(false, Ordering::Relaxed); }
    }

    pub static GATE: Gate = Gate::new();

    pub fn tracing() -> bool { false }
    pub fn trace(_step: &str) {}

    pub struct Ack;
    impl Ack {
        pub fn done(self) -> bool { false }
        pub fn refuse(self) -> bool { false }
    }

    pub fn serve(_on_message: impl Fn(String, Ack) + Send + Sync + 'static) {}
    pub fn serve_with(_app: &str, _gate: &'static Gate, _on_message: impl Fn(String, Ack) + Send + Sync + 'static) {}
    pub fn acquire(_message: &str) -> Role { Role::Primary(InstanceGuard) }
    pub fn send_followup(_message: &str) -> bool { false }
    pub fn acquire_in(_app: &str, _message: &str, _lim: &Limits) -> Role { Role::Primary(InstanceGuard) }
}

pub mod hash {
    use std::io::Read;
    use std::path::Path;

    #[derive(Debug, Clone, Default)]
    pub struct Hashes {
        pub md5: String,
        pub sha1: String,
        pub sha256: String,
        pub sha384: String,
        pub sha512: String,
        pub crc32: String,
        pub size: u64,
    }

    #[derive(Debug)]
    pub struct Cancelled;

    impl std::fmt::Display for Cancelled {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Cancelled")
        }
    }
    impl std::error::Error for Cancelled {}

    pub fn compute(
        _path: &Path,
        _on_progress: &mut dyn FnMut(u64, u64),
        _cancel: &dyn Fn() -> bool,
    ) -> anyhow::Result<Hashes> {
        anyhow::bail!("hash not implemented on Linux yet")
    }

    pub fn compute_reader(
        _reader: &mut dyn Read,
        _total: u64,
        _on_progress: &mut dyn FnMut(u64, u64),
        _cancel: &dyn Fn() -> bool,
    ) -> anyhow::Result<Hashes> {
        anyhow::bail!("hash not implemented on Linux yet")
    }
}

pub mod known {
    use std::path::PathBuf;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum KnownFolder { Desktop, Downloads, Documents, Pictures, Music, Videos, Profile }

    impl KnownFolder {
        /// The name Explorer's "This PC" gives the folder; there is no such namespace here, so it is the folder's own path.
        pub fn this_pc_name(self) -> &'static str {
            match self {
                KnownFolder::Desktop => "Desktop",
                KnownFolder::Downloads => "Downloads",
                KnownFolder::Documents => "Documents",
                KnownFolder::Pictures => "Pictures",
                KnownFolder::Music => "Music",
                KnownFolder::Videos => "Videos",
                KnownFolder::Profile => "~",
            }
        }
        pub const PINNED_DEFAULTS: [KnownFolder; 6] = [
            KnownFolder::Desktop,
            KnownFolder::Downloads,
            KnownFolder::Documents,
            KnownFolder::Pictures,
            KnownFolder::Music,
            KnownFolder::Videos,
        ];

        pub fn title(self) -> &'static str {
            match self {
                Self::Desktop => "Desktop",
                Self::Downloads => "Downloads",
                Self::Documents => "Documents",
                Self::Pictures => "Pictures",
                Self::Music => "Music",
                Self::Videos => "Videos",
                Self::Profile => "Home",
            }
        }

        pub fn path(self) -> Option<PathBuf> {
            match self {
                Self::Desktop => dirs::desktop_dir(),
                Self::Downloads => dirs::download_dir(),
                Self::Documents => dirs::document_dir(),
                Self::Pictures => dirs::picture_dir(),
                Self::Music => dirs::audio_dir(),
                Self::Videos => dirs::video_dir(),
                Self::Profile => dirs::home_dir(),
            }
        }
    }

    pub fn known_folders() -> Vec<(KnownFolder, PathBuf)> {
        [
            KnownFolder::Profile,
            KnownFolder::Desktop,
            KnownFolder::Downloads,
            KnownFolder::Documents,
            KnownFolder::Pictures,
            KnownFolder::Music,
            KnownFolder::Videos,
        ]
        .into_iter()
        .filter_map(|k| k.path().filter(|p| p.exists()).map(|p| (k, p)))
        .collect()
    }
}

pub mod listing {
    use std::path::Path;
    use std::time::UNIX_EPOCH;
    use rf_core::{Entry, EntryKind};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ListError {
        NotFound,
        AccessDenied,
        InvalidName,
        NotReady,
        NetworkPath,
        ServerSilent,
        Os(u32),
        Cancelled,
    }

    impl std::fmt::Display for ListError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::NotFound => f.write_str("not found"),
                Self::AccessDenied => f.write_str("access denied"),
                Self::InvalidName => f.write_str("invalid name"),
                Self::NotReady => f.write_str("not ready"),
                Self::NetworkPath => f.write_str("network path"),
                Self::ServerSilent => f.write_str("server did not answer"),
                Self::Os(code) => write!(f, "OS error {code}"),
                Self::Cancelled => f.write_str("cancelled"),
            }
        }
    }
    impl std::error::Error for ListError {}

    fn map_err(e: std::io::Error) -> ListError {
        match e.kind() {
            std::io::ErrorKind::NotFound => ListError::NotFound,
            std::io::ErrorKind::PermissionDenied => ListError::AccessDenied,
            _ => ListError::Os(e.raw_os_error().unwrap_or(0) as u32),
        }
    }

    fn entry_from(name: &str, meta: &std::fs::Metadata, link: bool) -> Entry {
        let is_dir = meta.is_dir();
        let kind = if is_dir { EntryKind::Dir } else { EntryKind::File };
        let to_ms = |t: std::io::Result<std::time::SystemTime>| -> i64 {
            t.ok()
                .and_then(|s| s.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as i64)
        };
        let mut attrs = 0u32;
        if is_dir { attrs |= rf_core::entry::attrs::DIRECTORY; }
        if name.starts_with('.') { attrs |= rf_core::entry::attrs::HIDDEN; }
        if meta.permissions().readonly() { attrs |= rf_core::entry::attrs::READONLY; }
        if link { attrs |= rf_core::entry::attrs::REPARSE_POINT; }
        let mut e = Entry::new(
            name,
            kind,
            if is_dir { 0 } else { meta.len() },
            to_ms(meta.modified()),
            to_ms(meta.created()),
            attrs,
        );
        e.link = link;
        e
    }

    /// Minimal `read_dir` scaffolding so opening a folder works; full POSIX
    /// listing with tests lands in the next PR.
    pub fn list_dir(
        dir: &Path,
        batch_size: usize,
        cancel: &dyn Fn() -> bool,
        on_batch: &mut dyn FnMut(Vec<Entry>),
    ) -> Result<usize, ListError> {
        let rd = std::fs::read_dir(dir).map_err(map_err)?;
        let cap = batch_size.max(1).min(4096);
        let mut batch = Vec::with_capacity(cap);
        let mut total = 0usize;
        for item in rd {
            if cancel() {
                return Err(ListError::Cancelled);
            }
            let Ok(de) = item else { continue };
            let name = de.file_name().to_string_lossy().into_owned();
            let link = de.file_type().map_or(false, |ft| ft.is_symlink());
            let Ok(meta) = de.metadata().or_else(|_| std::fs::symlink_metadata(de.path())) else { continue };
            batch.push(entry_from(&name, &meta, link));
            total += 1;
            if batch.len() >= cap {
                on_batch(std::mem::replace(&mut batch, Vec::with_capacity(cap)));
            }
        }
        if !batch.is_empty() {
            on_batch(batch);
        }
        Ok(total)
    }

    pub fn stat_entry(dir: &Path, name: &str) -> Result<Option<Entry>, ListError> {
        let path = dir.join(name);
        let link = std::fs::symlink_metadata(&path).map_or(false, |m| m.file_type().is_symlink());
        match std::fs::metadata(&path).or_else(|_| std::fs::symlink_metadata(&path)) {
            Ok(meta) => Ok(Some(entry_from(name, &meta, link))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(map_err(e)),
        }
    }
}

pub mod look {
    pub mod keys {
        pub const VK_RETURN: u32 = 0x0D;
        pub const VK_ESCAPE: u32 = 0x1B;
        pub const VK_SPACE: u32 = 0x20;
        pub const VK_LEFT: u32 = 0x25;
        pub const VK_UP: u32 = 0x26;
        pub const VK_RIGHT: u32 = 0x27;
        pub const VK_DOWN: u32 = 0x28;
        pub const VK_F5: u32 = 0x74;
        pub const VK_F11: u32 = 0x7A;
        pub const HOLD_CLOSE_MS: u64 = 750;
        pub const GUARD_MS: u64 = 1000;

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum LookKey { Space, Enter, Escape, Up, Down, Left, Right, F5, F11 }
        impl LookKey {
            pub fn from_vk(_vk: u32) -> Option<LookKey> { None }
        }

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum LookAction { Toggle, RunAndClose, Close, Reload, Fullscreen, SelectionMoved }

        #[derive(Default)]
        pub struct KeyGate;
        impl KeyGate {
            pub fn new() -> KeyGate { KeyGate }
            pub fn foreground_changed(&mut self) {}
            pub fn space_held(&self) -> bool { false }
            pub fn pointer_used(&mut self) {}
            pub fn on_key(&mut self, _vk: u32, _down: bool, _modifiers: bool, _now_ms: u64, _target_ok: bool) -> Option<LookAction> {
                None
            }
        }
    }

    pub mod target {
        use std::path::PathBuf;

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum TargetKind { Explorer, Desktop, Dialog, Everything, DirectoryOpus, None }

        pub enum ExplorerPlace {
            Path(PathBuf),
            Shell(String),
            None,
        }

        pub fn classify(_class: &str, _title: &str, _has_shell_view: bool, _has_dui_view: bool) -> TargetKind {
            TargetKind::None
        }
        pub fn foreground_target() -> (TargetKind, isize) { (TargetKind::None, 0) }
        pub fn is_typing(_hwnd: isize) -> bool { false }
        pub fn selected_path(_kind: TargetKind, _hwnd: isize) -> Option<PathBuf> { None }
        pub fn explorer_place(_hwnd: isize) -> Option<crate::explorer_catch::Caught> { None }
        pub fn explorer_place_now(_hwnd: isize) -> ExplorerPlace { ExplorerPlace::None }
    }

    pub mod hook {
        use super::keys::LookAction;
        use super::target::TargetKind;

        pub struct LookEvent {
            pub action: LookAction,
            pub target: TargetKind,
            pub hwnd: isize,
        }

        pub struct HookHandle;
        impl HookHandle {
            pub fn stop(self) {}
        }

        pub fn set_own_windows(_hwnds: Vec<isize>) {}
        pub fn pointer_in_preview() {}
        pub fn start(_on_event: impl Fn(LookEvent) + Send + 'static) -> HookHandle { HookHandle }
    }

    pub mod win {
        pub fn work_area_at_cursor() -> [f32; 4] { [0.0, 0.0, 1920.0, 1080.0] }
        pub fn work_area_of(_hwnd: isize) -> [f32; 4] { [0.0, 0.0, 1920.0, 1080.0] }
        pub fn allow_any_foreground() {}
        pub fn set_topmost(_hwnd: isize, _on: bool) {}
        pub fn set_rect(_hwnd: isize, _rect: [f32; 4], _scale: f32) {}
        pub fn set_show_in_taskbar(_hwnd: isize, _show: bool) {}
        pub fn process_running(_exe: &str) -> bool { false }
        pub fn in_top_strip(_p: (i32, i32), _width: i32, _strip: i32) -> bool { false }
        pub fn pointer_in_top_strip(_hwnd: isize, _strip: i32) -> bool { false }
        pub fn raise_without_focus(_hwnd: isize) {}
    }

    pub mod decode {
        use std::path::Path;
        use crate::thumbs::Bgra;

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum DecodedSource {
            Image,
            WindowsCodec,
            EmbeddedJpeg,
            ShellThumbnail,
            ShellImage,
        }

        pub struct Decoded {
            pub source: DecodedSource,
            pub frames: Vec<(Bgra, u32)>,
            pub orientation: u8,
            pub exif: Vec<(String, String)>,
            pub width: u32,
            pub height: u32,
        }

        pub fn is_raw(_ext: &str) -> bool { false }
        pub fn decode_raw_preview(_path: &Path, _max_side: u32) -> Option<Decoded> { None }

        /// `img` in BGRA, its long side at most `max_side` (never enlarged).
        pub(crate) fn bgra_within(img: image::RgbaImage, max_side: u32) -> Bgra {
            let (w, h) = img.dimensions();
            let img = if w.max(h) > max_side && max_side > 0 {
                let scale = f64::from(max_side) / f64::from(w.max(h));
                let (nw, nh) = (((f64::from(w) * scale).round() as u32).max(1), ((f64::from(h) * scale).round() as u32).max(1));
                image::imageops::resize(&img, nw, nh, image::imageops::FilterType::CatmullRom)
            } else {
                img
            };
            let (width, height) = img.dimensions();
            let mut data = img.into_raw();
            for px in data.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            Bgra { width, height, data }
        }

        /// The picture through the `image` crate, turned as its EXIF says.
        fn decode_image(path: &Path, max_side: u32) -> anyhow::Result<Decoded> {
            use image::ImageDecoder;
            let reader = image::ImageReader::open(path)?.with_guessed_format()?;
            let mut decoder = reader.into_decoder()?;
            let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
            let mut img = image::DynamicImage::from_decoder(decoder)?;
            img.apply_orientation(orientation);
            let rgba = img.into_rgba8();
            let (width, height) = rgba.dimensions();
            Ok(Decoded { source: DecodedSource::Image, frames: vec![(bgra_within(rgba, max_side), 0)], orientation: 1, exif: Vec::new(), width, height })
        }

        pub fn dimensions(path: &Path) -> Option<(u32, u32)> {
            image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()
        }
        pub fn decode_full(path: &Path, max_side: u32) -> anyhow::Result<Decoded> {
            decode_image(path, max_side)
        }
        pub fn decode_picture(path: &Path, max_side: u32) -> anyhow::Result<Decoded> {
            decode_image(path, max_side)
        }
        pub fn decode_whole(path: &Path) -> anyhow::Result<Decoded> {
            decode_image(path, u32::MAX)
        }
        pub fn decode_svg_whole(_path: &Path, _max_side: u32) -> anyhow::Result<Decoded> {
            anyhow::bail!("SVG conversion is not available on Linux yet")
        }
        pub fn decode_raw_whole(_path: &Path) -> anyhow::Result<Decoded> {
            anyhow::bail!("RAW conversion is not available on Linux yet")
        }
        pub fn decode_raw_detail(
            path: &Path,
            max_side: u32,
            _preview_orientation: u8,
            _preview_size: (u32, u32),
        ) -> anyhow::Result<Decoded> {
            decode_image(path, max_side)
        }
        pub fn same_raw_aspect(_a: (u32, u32), _b: (u32, u32)) -> bool { true }
    }

    pub mod pdf {
        use std::path::Path;
        use crate::thumbs::Bgra;

        pub const MAX_WIDTH: u32 = 4096;

        #[derive(Debug, PartialEq, Eq)]
        pub enum PdfError { Password, Unreadable }
        impl std::fmt::Display for PdfError {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("PDF password error")
            }
        }
        impl std::error::Error for PdfError {}

        pub struct Pdf;
        impl Pdf {
            pub fn open(_path: &Path, _password: Option<&str>) -> anyhow::Result<Pdf> {
                anyhow::bail!("PDF preview not implemented on Linux yet")
            }
            pub fn page_count(&self) -> u32 { 0 }
            pub fn page_size(&self, _index: u32) -> anyhow::Result<(f32, f32)> { Ok((0.0, 0.0)) }
            pub fn render(&self, _index: u32, _width: u32) -> anyhow::Result<Bgra> {
                anyhow::bail!("PDF preview not implemented on Linux yet")
            }
        }
    }
}

pub mod memory {
    pub fn trim_working_set() {}
}

pub mod openrules {
    use std::path::Path;
    use std::sync::{Arc, OnceLock};
    use parking_lot::RwLock;
    use rf_core::openrules::OpenRule;

    fn store() -> &'static RwLock<Arc<Vec<OpenRule>>> {
        static RULES: OnceLock<RwLock<Arc<Vec<OpenRule>>>> = OnceLock::new();
        RULES.get_or_init(|| RwLock::new(Arc::new(Vec::new())))
    }

    pub fn set(rules: Vec<OpenRule>) { *store().write() = Arc::new(rules); }
    pub fn rules() -> Arc<Vec<OpenRule>> { store().read().clone() }
    pub fn programs_for(_path: &Path) -> Vec<String> { Vec::new() }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Opened { Default, With(String) }

    pub fn default_for(_path: &Path, _rules: &[OpenRule], _is_dir: impl Fn(&Path) -> bool) -> Option<String> { None }
    pub fn open(path: &Path) -> anyhow::Result<Opened> {
        crate::shell::open(path)?;
        Ok(Opened::Default)
    }
    pub fn open_in_order(path: &Path, _key: rf_core::sort::SortKey, _ascending: bool) -> anyhow::Result<Opened> {
        open(path)
    }
    pub fn open_in(_program: &str, _file: &Path) -> anyhow::Result<()> {
        anyhow::bail!("open_in not implemented on Linux yet")
    }
    pub fn open_many(paths: Vec<std::path::PathBuf>) {
        for p in paths {
            let _ = std::process::Command::new("xdg-open").arg(p).spawn();
        }
    }
    pub fn set_open_alone(_on: bool) {}
}

pub mod organize {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use rf_core::organize::{FileFact, FileKind, ProtectedPaths, Step};

    pub trait Recycler {
        fn can_recycle(&self, path: &Path) -> bool;
        fn bin_takes(&self, _path: &Path) -> bool { true }
        fn recycle(&self, paths: &[PathBuf]) -> anyhow::Result<Vec<(PathBuf, PathBuf)>>;
    }

    pub const SETTLE_MS: i64 = 10_000;
    pub const AUTO_CAP: usize = 500;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Why { Gone, NotAFile, Hidden, Partial, OutsideRoot, Link, InUse, TooYoung, NoRecycleBin, BinRefuses, Changed }
    impl Why {
        pub fn text(self) -> &'static str { "" }
        pub fn retry_later(self) -> bool { false }
    }

    #[derive(Debug, Clone)]
    pub struct Skip { pub path: PathBuf, pub why: Why }
    #[derive(Debug, Clone)]
    pub struct Failure { pub path: PathBuf, pub message: String }

    #[derive(Debug, Clone, Default)]
    pub struct Record {
        pub token: u64,
        pub moves: Vec<(PathBuf, PathBuf)>,
        pub recycled: Vec<(PathBuf, PathBuf)>,
        pub created_dirs: Vec<PathBuf>,
    }
    impl Record {
        pub fn count(&self) -> usize { self.moves.len() + self.recycled.len() }
    }

    #[derive(Debug, Clone, Default)]
    pub struct Report {
        pub record: Record,
        pub failed: Vec<Failure>,
        pub skipped: Vec<Skip>,
        pub deferred_by_cap: usize,
        pub cancelled: bool,
    }
    impl Report {
        pub fn retry_later(&self) -> Vec<PathBuf> { Vec::new() }
    }

    #[derive(Debug, Clone)]
    pub struct RunOptions { pub automatic: bool, pub cap: usize, pub now_ms: i64 }
    impl RunOptions {
        pub fn manual(now_ms: i64) -> Self { Self { automatic: false, cap: usize::MAX, now_ms } }
        pub fn automatic(now_ms: i64) -> Self { Self { automatic: true, cap: AUTO_CAP, now_ms } }
    }

    pub struct ShellRecycler { pub tracker: Arc<crate::fileops::Tracker> }
    impl Recycler for ShellRecycler {
        fn can_recycle(&self, _path: &Path) -> bool { false }
        fn recycle(&self, _paths: &[PathBuf]) -> anyhow::Result<Vec<(PathBuf, PathBuf)>> {
            anyhow::bail!("not implemented on Linux yet")
        }
    }

    #[derive(Debug, Clone, Copy, Default)]
    pub struct BinSettings { pub disabled: bool, pub max_bytes: Option<u64>, pub drive_bytes: u64 }
    pub fn bin_accepts(_s: BinSettings, _size: u64) -> bool { false }
    pub fn bin_settings(_path: &Path) -> BinSettings { BinSettings::default() }
    pub fn move_no_replace(from: &Path, to: &Path) -> std::io::Result<()> { crate::fileops::rename_no_replace(from, to) }
    pub fn run(_steps: &[Step], _opts: &RunOptions, _recycler: &dyn Recycler, _progress: &dyn Fn(usize, usize, &str), _cancel: &AtomicBool) -> Report {
        Report::default()
    }

    #[derive(Debug, Clone, Default)]
    pub struct UndoReport { pub restored: usize, pub failed: Vec<Failure> }
    pub fn undo_moves(_rec: &Record) -> UndoReport { UndoReport::default() }
    pub fn redo_moves(_rec: &Record) -> UndoReport { UndoReport::default() }
    pub fn scan(_root: &Path, _subfolders: bool, _classify: fn(&str) -> FileKind, _protected: &ProtectedPaths, _cancelled: &dyn Fn() -> bool) -> Vec<FileFact> {
        Vec::new()
    }
    pub fn facts_for_names(_dir: &Path, _names: &[String], _classify: fn(&str) -> FileKind) -> Vec<FileFact> { Vec::new() }
    pub fn facts_for_paths(_paths: &[PathBuf], _classify: fn(&str) -> FileKind) -> Vec<FileFact> { Vec::new() }
    pub fn folder_problem(_root: &Path) -> Option<String> { None }
    pub fn exists(p: &Path) -> bool { p.exists() }
}

pub mod osver {
    pub const SYSTEM_BACKDROP_BUILD: u32 = 22621;
    pub fn build() -> u32 { 0 }
    /// Whether windows can be see-through with a blur behind them, as Windows 11's Mica: KDE Plasma (its blur protocol, which GPUI
    /// asks for) and Hyprland (it blurs see-through windows itself) on Wayland. `RUSTYFILES_BACKDROP=1` turns it on anywhere a
    /// compositor blurs, `=0` off. Elsewhere windows stay opaque, as the "Solid" material.
    pub fn system_backdrops() -> bool {
        static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *V.get_or_init(|| {
            match std::env::var("RUSTYFILES_BACKDROP").ok().as_deref() {
                Some("1") => return true,
                Some("0") => return false,
                _ => {}
            }
            let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
            let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_ascii_lowercase();
            wayland && (desktop.contains("kde") || desktop.contains("hyprland"))
        })
    }
    pub fn has_system_backdrops(_build: u32) -> bool { false }
}

pub mod ownfolder {
    use std::path::{Path, PathBuf};

    pub fn is_inside(dir: &Path, root: &Path) -> bool { dir.starts_with(root) }
    pub fn install_root(_exe: &Path) -> Option<PathBuf> { None }
    pub fn neutral(profile: Option<PathBuf>, temp: PathBuf) -> PathBuf { profile.unwrap_or(temp) }
    pub fn must_leave(_exe: &Path, _cwd: &Path) -> bool { false }
    pub fn leave() -> Option<PathBuf> { None }
}

pub mod pane_picture {
    use std::path::Path;
    use crate::thumbs::Bgra;

    pub fn handles(_path: &Path) -> bool { false }
    pub fn decode(_path: &Path, _max_side: u32) -> anyhow::Result<Bgra> {
        anyhow::bail!("not implemented on Linux yet")
    }
}

pub mod pe {
    use std::path::Path;

    #[derive(Debug, Clone, Default)]
    pub struct PeInfo {
        pub arch: &'static str,
        pub version: Option<String>,
        pub product: Option<String>,
        pub company: Option<String>,
        pub description: Option<String>,
        pub product_version: Option<String>,
        pub copyright: Option<String>,
        pub original_filename: Option<String>,
        pub language: Option<String>,
        pub trademarks: Option<String>,
        pub internal_name: Option<String>,
    }

    pub fn info(_path: &Path) -> Option<PeInfo> { None }
}

pub mod portable {
    use std::path::{Path, PathBuf};

    pub fn data_dir_for(_exe: &Path, _is_file: &dyn Fn(&Path) -> bool) -> Option<PathBuf> { None }
    pub fn data_dir() -> Option<PathBuf> { None }
    pub fn launcher() -> Option<PathBuf> { None }
    pub fn mark_window(_hwnd: isize, _app_id: &str) {}
}

pub mod psd_thumb {
    use std::path::Path;
    use crate::thumbs::Bgra;

    pub fn handles(_path: &Path) -> bool { false }
    pub fn thumbnail(_path: &Path, _size: u32) -> Option<Bgra> { None }
}

pub mod recycle {
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone)]
    pub struct RecycleItem {
        pub name: String,
        pub original_location: String,
        pub deleted_ms: i64,
        pub size: u64,
        pub parsing_path: String,
        pub is_dir: bool,
    }

    #[derive(Debug, Clone, Default)]
    pub struct Restored {
        pub done: usize,
        pub gone: usize,
        pub taken: Vec<(PathBuf, PathBuf)>,
    }

    pub struct ShellBin;
    impl crate::organize::Recycler for ShellBin {
        fn can_recycle(&self, path: &Path) -> bool { path.symlink_metadata().is_ok() }
        fn recycle(&self, paths: &[PathBuf]) -> anyhow::Result<Vec<(PathBuf, PathBuf)>> {
            paths.iter().map(|p| crate::trash::trash(p).map(|b| (p.clone(), b)).map_err(|e| anyhow::anyhow!("{}: {e}", p.display()))).collect()
        }
    }
    impl rf_core::recycle_bin::BinBackend for ShellBin {
        fn list_keys(&self) -> anyhow::Result<Vec<String>> { list_keys_only() }
        fn delete_keys(&self, keys: &[String]) -> anyhow::Result<()> { delete_by_keys(keys) }
    }

    pub fn attribute_survey() -> anyhow::Result<(usize, usize, usize, usize, usize)> { Ok((0, 0, 0, 0, 0)) }
    /// The keys of the trash's items: each one's path in a trash's `files/`.
    pub fn list_keys_only() -> anyhow::Result<Vec<String>> { Ok(crate::trash::list().into_iter().map(|i| i.parsing_path).collect()) }
    pub fn list() -> anyhow::Result<Vec<RecycleItem>> { Ok(crate::trash::list()) }
    pub fn restore(items: &[RecycleItem]) -> anyhow::Result<()> { crate::trash::restore(items) }
    pub fn restore_moved(pairs: &[(PathBuf, PathBuf)], cancel: &dyn Fn() -> bool) -> Restored { crate::trash::restore_moved(pairs, cancel) }
    /// Cut from the trash: put back where they were (no clipboard trick of the shell's here).
    pub fn cut(items: &[RecycleItem]) -> anyhow::Result<()> { crate::trash::restore(items) }
    pub fn in_bin(path: &Path) -> bool { crate::trash::in_bin(path) }
    pub fn delete_by_keys(keys: &[String]) -> anyhow::Result<()> {
        let trash = crate::trash::trash_dirs();
        for k in keys {
            let p = PathBuf::from(k);
            // (only what lies in a trash: a key is never any other path)
            if trash.iter().any(|t| p.starts_with(t.join("files"))) {
                crate::trash::delete_item(&p)?;
            }
        }
        Ok(())
    }
    pub fn empty(_confirm: bool) -> anyhow::Result<()> { crate::trash::empty() }
    pub fn info() -> anyhow::Result<(u64, u64)> {
        let items = crate::trash::list();
        Ok((items.len() as u64, items.iter().map(|i| i.size).sum()))
    }
    pub fn drag_out(_owner: isize, _ui_thread: u32, _keys: &[String]) -> anyhow::Result<u32> {
        anyhow::bail!("dragging out of the trash is not available on Linux yet")
    }
    pub fn drop_into(_owner: isize, _dir: &std::path::Path, _bin_paths: &[std::path::PathBuf]) -> anyhow::Result<()> {
        anyhow::bail!("dropping trash items is not available on Linux yet")
    }
}

pub mod rotate {
    use std::path::Path;

    pub fn can_rotate(_p: &Path) -> bool { false }
    pub fn next_orientation(cur: u16, _clockwise: bool) -> u16 { cur }
    pub fn rotate(_path: &Path, _clockwise: bool) -> anyhow::Result<()> {
        anyhow::bail!("rotate not implemented on Linux yet")
    }
}

pub mod runcmd {
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    use rf_core::addrcmd::CommandLine;

    #[derive(Debug, Clone)]
    pub struct Found {
        pub exe: PathBuf,
        pub args: String,
    }

    #[derive(Debug, Clone)]
    pub enum Started { Yes, Declined, Pending, Failed(String) }

    pub fn is_program_file(_p: &Path) -> bool { false }
    pub fn search_dirs() -> Vec<PathBuf> { Vec::new() }
    pub fn find(_readings: &[CommandLine], _work_dir: &Path) -> Option<Found> { None }
    pub fn find_with(
        _readings: &[CommandLine],
        _work_dir: &Path,
        _dirs: &[PathBuf],
        _exists: &dyn Fn(&Path) -> bool,
    ) -> Option<Found> {
        None
    }
    pub fn start(_found: &Found, _work_dir: &Path) -> Started { Started::Failed("not implemented on Linux yet".into()) }
    pub fn wait_for_start(_rx: &std::sync::mpsc::Receiver<Result<(), (u32, String)>>, _limit: Duration) -> Started {
        Started::Pending
    }
}

pub mod runfind {
    pub use crate::runcmd::{Found, find, is_program_file, search_dirs};
}

pub mod search {
    use std::path::PathBuf;
    use rf_core::Entry;

    #[derive(Debug, Clone)]
    pub struct SearchQuery {
        pub root: PathBuf,
        pub pattern: String,
        pub include_hidden: bool,
        pub max_results: usize,
    }

    #[derive(Debug, Clone)]
    pub struct SearchHit {
        pub path: PathBuf,
        pub entry: Entry,
    }

    #[derive(Debug, Clone, Default)]
    pub struct SearchStats {
        pub dirs_scanned: usize,
        pub entries_scanned: usize,
        pub hits: usize,
        pub skipped_dirs: usize,
        pub truncated: bool,
        pub cancelled: bool,
    }

    pub fn search(
        _query: &SearchQuery,
        _cancel: &dyn Fn() -> bool,
        _on_batch: &mut dyn FnMut(Vec<SearchHit>),
    ) -> anyhow::Result<SearchStats> {
        Ok(SearchStats::default())
    }
}

pub mod shell {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::Mutex;

    pub fn ensure_com() {}
    pub fn mark_ui_thread() {}
    pub fn suppress_critical_error_dialogs() {}
    pub fn notify_updated(_dir: &Path) {}
    pub fn note_recent(_path: &Path) {}
    pub fn records_recent(_path: &Path) -> bool { false }

    /// The terminal chosen in Settings (a program, and a profile that Linux terminals have no common way to take).
    static TERMINAL: Mutex<String> = Mutex::new(String::new());

    pub fn set_terminal(program: &str, _profile: &str) {
        *TERMINAL.lock().unwrap_or_else(|e| e.into_inner()) = program.trim().trim_matches('"').to_string();
    }

    /// Starts a program detached from us, its output thrown away.
    fn spawn(cmd: &mut Command) -> anyhow::Result<()> {
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = cmd.spawn()?;
        // (reap it on a thread of its own, so no zombie stays behind)
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    fn on_path(name: &str) -> Option<PathBuf> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file())
    }

    /// Opens a file or folder with the desktop's default program (xdg-open).
    pub fn open(path: &Path) -> anyhow::Result<()> {
        spawn(Command::new("xdg-open").arg(path)).map_err(|e| anyhow::anyhow!("xdg-open {}: {e}", path.display()))
    }

    /// No desktop-neutral "Open with" chooser exists: the default program opens it.
    pub fn open_with(path: &Path) -> anyhow::Result<()> {
        open(path)
    }

    pub fn open_with_dialog<O>(_owner: O, path: &Path) -> anyhow::Result<()> {
        open(path)
    }

    pub fn properties(_path: &Path) -> anyhow::Result<()> { Ok(()) }

    pub fn run_program(program: &Path, args: &str, dir: Option<&Path>) -> anyhow::Result<()> {
        let mut cmd = Command::new(program);
        cmd.args(args.split_whitespace());
        if let Some(d) = dir {
            cmd.current_dir(d);
        }
        spawn(&mut cmd)
    }

    /// The terminal to start: the one chosen in Settings, else $TERMINAL, else the first common one installed.
    fn terminal() -> Option<PathBuf> {
        let chosen = TERMINAL.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if !chosen.is_empty() {
            let p = PathBuf::from(&chosen);
            return if p.is_absolute() { Some(p) } else { on_path(&chosen) };
        }
        if let Some(t) = std::env::var("TERMINAL").ok().filter(|t| !t.is_empty()).and_then(|t| on_path(&t)) {
            return Some(t);
        }
        ["konsole", "gnome-terminal", "kgx", "xfce4-terminal", "alacritty", "kitty", "foot", "wezterm", "ghostty", "xterm"].iter().find_map(|n| on_path(n))
    }

    pub fn open_terminal(dir: &Path) -> anyhow::Result<()> {
        let Some(t) = terminal() else { anyhow::bail!("no terminal program found (set one in Settings or $TERMINAL)") };
        let mut cmd = Command::new(&t);
        // (most terminals start in their own working folder; konsole and a few others also take it as an option)
        match t.file_name().and_then(|n| n.to_str()).unwrap_or_default() {
            "konsole" => {
                cmd.arg("--workdir").arg(dir);
            }
            "gnome-terminal" | "xfce4-terminal" | "kgx" => {
                cmd.arg(format!("--working-directory={}", dir.display()));
            }
            _ => {}
        }
        cmd.current_dir(dir);
        spawn(&mut cmd)
    }

    /// A terminal "as administrator" has no single meaning here: an ordinary terminal opens, where sudo asks.
    pub fn open_terminal_admin(dir: &Path) -> anyhow::Result<()> {
        open_terminal(dir)
    }

    pub fn resolve_shell_path(s: &str) -> Option<PathBuf> {
        let t = s.trim().trim_matches('"');
        if let Some(rest) = t.strip_prefix("~/") {
            return std::env::var_os("HOME").map(|h| PathBuf::from(h).join(rest));
        }
        let p = PathBuf::from(t);
        p.is_absolute().then_some(p)
    }

    pub fn is_windows_terminal(_exe: &str) -> bool { false }
}

pub mod single_instance {
    pub enum Role {
        Primary(InstanceGuard),
        Forwarded,
    }

    pub struct InstanceGuard;
    pub struct Presence;

    pub fn session_id() -> u32 { 0 }
    pub fn instance_name() -> String { "rustyfiles".into() }
    pub fn announce(_what: &str) -> Option<Presence> { Some(Presence) }
    pub fn is_announced(_what: &str) -> bool { false }
    pub fn wait_until_gone(_what: &str) -> bool { true }
    pub fn acquire(_message: &str) -> Role { Role::Primary(InstanceGuard) }
    pub fn acquire_app(_app: &str, _message: &str) -> Role { Role::Primary(InstanceGuard) }
    pub fn send_to(_app: &str, _message: &str) -> bool { false }
    pub fn serve(_on_message: impl Fn(String) + Send + Sync + 'static) {}
    pub fn serve_app(_app: &str, _on_message: impl Fn(String) + Send + Sync + 'static) {}
    pub fn elevated_copy_runs() -> bool { false }
    pub fn notice(title: &str, text: &str) { log::warn!("{title}: {text}"); }
    pub fn runs_elevated_elsewhere(_name: &str) -> bool { false }
    pub fn wait_for_process(pid: u32) -> bool {
        // gone when kill(pid, 0) says there is no such process
        for _ in 0..600 {
            if unsafe { libc::kill(pid as libc::pid_t, 0) } != 0 {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        false
    }
}

pub mod sta {
    pub fn run(f: impl FnOnce(isize) + Send + 'static) { std::thread::spawn(move || f(0)); }
    pub fn run_drag(f: impl FnOnce(isize) + Send + 'static) { std::thread::spawn(move || f(0)); }
    pub fn run_preview(f: impl FnOnce(isize) + Send + 'static) { std::thread::spawn(move || f(0)); }
    pub fn call<R: Send + 'static>(limit: std::time::Duration, f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || { let _ = tx.send(f()); });
        rx.recv_timeout(limit).ok()
    }
}

pub mod thumbs {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    #[derive(Clone)]
    pub struct Bgra {
        pub width: u32,
        pub height: u32,
        pub data: Vec<u8>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Icon, Thumbnail, ThumbnailOnly }

    pub fn has_provider(_ext: &str) -> bool { false }
    pub fn keep_gdiplus_alive() {}
    pub fn folder_has_own_icon(_attrs: u32) -> bool { false }
    pub fn has_unique_icon(_ext: &str) -> bool { false }
    /// A picture file's own thumbnail, decoded here (no desktop thumbnailer is asked yet).
    pub fn picture_only(path: &Path, size: u32) -> Option<Bgra> {
        crate::look::decode::decode_picture(path, size).ok()?.frames.into_iter().next().map(|(b, _)| b)
    }
    pub fn get_image(path: &Path, size: u32, kind: Kind) -> anyhow::Result<Bgra> {
        match kind {
            Kind::Icon => anyhow::bail!("file icons are not available on Linux yet"),
            Kind::Thumbnail | Kind::ThumbnailOnly => picture_only(path, size)
                .ok_or_else(|| anyhow::anyhow!("no thumbnail for {}", path.display())),
        }
    }

    #[derive(Clone)]
    pub struct Request {
        pub key: u64,
        pub path: PathBuf,
        pub size: u32,
        pub kind: Kind,
        pub urgent: bool,
        pub fit: Option<u32>,
        pub keep_icon: bool,
        queued: std::time::Instant,
    }

    impl Request {
        pub fn new(key: u64, path: PathBuf, size: u32, kind: Kind) -> Self {
            Self { key, path, size, kind, urgent: false, fit: None, keep_icon: false, queued: std::time::Instant::now() }
        }
    }

    pub struct Response {
        pub key: u64,
        pub image: Option<Arc<Bgra>>,
        pub dropped: bool,
        pub waited: Duration,
        pub took: Duration,
        pub urgent: bool,
    }

    /// Workers that make thumbnails off the UI thread. The newest request is made first (what scrolled into view last), and
    /// an urgent one before any other, as rf-win's pool does.
    pub struct ThumbPool {
        shared: Arc<PoolShared>,
    }

    struct PoolShared {
        queue: parking_lot::Mutex<Vec<Request>>,
        wake: parking_lot::Condvar,
    }

    impl ThumbPool {
        pub fn new(workers: usize, on_done: impl Fn(Response) + Send + Sync + 'static) -> Self {
            Self::with_priority(workers, false, on_done)
        }

        pub fn with_priority(workers: usize, _foreground: bool, on_done: impl Fn(Response) + Send + Sync + 'static) -> Self {
            let shared = Arc::new(PoolShared { queue: parking_lot::Mutex::new(Vec::new()), wake: parking_lot::Condvar::new() });
            let on_done: Arc<dyn Fn(Response) + Send + Sync> = Arc::new(on_done);
            for i in 0..workers.max(1) {
                let (shared, on_done) = (Arc::downgrade(&shared), on_done.clone());
                let _ = std::thread::Builder::new().name(format!("rf-thumbs-{i}")).spawn(move || {
                    loop {
                        let Some(pool) = shared.upgrade() else { return };
                        let req = {
                            let mut q = pool.queue.lock();
                            loop {
                                let urgent = q.iter().rposition(|r| r.urgent);
                                if let Some(i) = urgent {
                                    break Some(q.remove(i));
                                }
                                if let Some(r) = q.pop() {
                                    break Some(r);
                                }
                                // (wakes now and then so that a dropped pool lets its workers end)
                                if pool.wake.wait_for(&mut q, Duration::from_millis(500)).timed_out() {
                                    break None;
                                }
                            }
                        };
                        drop(pool);
                        let Some(req) = req else { continue };
                        let waited = req.queued.elapsed();
                        let start = std::time::Instant::now();
                        let size = req.fit.map_or(req.size, |f| f.min(req.size).max(1));
                        let image = get_image(&req.path, size, req.kind).ok().map(Arc::new);
                        on_done(Response { key: req.key, image, dropped: false, waited, took: start.elapsed(), urgent: req.urgent });
                    }
                });
            }
            ThumbPool { shared }
        }

        pub fn request(&self, mut req: Request) {
            req.queued = std::time::Instant::now();
            self.shared.queue.lock().push(req);
            self.shared.wake.notify_one();
        }

        pub fn clear(&self) {
            self.shared.queue.lock().clear();
        }
    }
    pub fn set_video_thumbnail(_f: fn(&Path, u32) -> Option<Bgra>) {}
    pub fn stand_in(_is_dir: bool, _ext: &str) -> PathBuf { PathBuf::new() }
}

pub mod toast_post {
    pub struct Button {
        pub label: String,
        pub argument: String,
    }

    pub struct Toast<'a> {
        pub tag: &'a str,
        pub title: &'a str,
        pub lines: &'a [&'a str],
        pub launch: &'a str,
        pub buttons: &'a [Button],
        pub stays: bool,
    }

    pub fn show(_app_id: &str, _toast: &Toast<'_>, _on_activate: impl Fn(String) + Send + Sync + 'static) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn remove(_app_id: &str, _tag: &str) {}
}

pub mod tree_watch {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    pub struct TreeWatch;
    #[derive(Debug, Clone, Default)]
    pub struct TreeChanges {
        pub paths: Vec<PathBuf>,
        pub rescan: bool,
    }

    pub fn watch_tree(_dir: &Path, _debounce: Duration, _on_change: impl Fn(TreeChanges) + Send + Sync + 'static) -> anyhow::Result<TreeWatch> {
        Ok(TreeWatch)
    }
}

pub mod volume {
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone, Default)]
    pub struct VolumeInfo {
        pub root: PathBuf,
        pub label: String,
        pub filesystem: String,
        pub serial: u32,
        pub total: u64,
        pub free: u64,
        pub drive_type: String,
    }

    impl VolumeInfo {
        pub fn serial_string(&self) -> String { format!("{:08X}", self.serial) }
    }

    pub fn drive_type_name(_t: u32) -> &'static str { "Fixed" }
    pub fn volume_info(root: &Path) -> anyhow::Result<VolumeInfo> {
        Ok(VolumeInfo { root: root.to_path_buf(), drive_type: "Fixed".into(), ..Default::default() })
    }
    pub fn set_label(_root: &Path, _label: &str) -> std::io::Result<()> { Ok(()) }
    pub fn bitlocker_state(_letter: char) -> Option<u32> { None }
    pub fn bitlocker_locked(_letter: char) -> bool { false }
    pub fn bitlocker_unlock_prompt(_letter: char) -> std::io::Result<()> { Ok(()) }
    pub fn removable_drives() -> Vec<(char, String)> { Vec::new() }
    pub fn eject(_drive_letter: char) -> anyhow::Result<()> { anyhow::bail!("eject not implemented on Linux yet") }
}

pub mod watch {
    use std::path::Path;
    use std::time::Duration;

    pub struct DirWatch;
    #[derive(Debug, Clone, Default)]
    pub struct Changes {
        pub names: Vec<String>,
        pub rescan: bool,
    }

    pub fn watch_dir(_dir: &Path, _debounce: Duration, _on_change: impl Fn() + Send + Sync + 'static) -> anyhow::Result<DirWatch> {
        Ok(DirWatch)
    }
    pub fn watch_dir_changes(_dir: &Path, _debounce: Duration, _on_change: impl Fn(Changes) + Send + Sync + 'static) -> anyhow::Result<DirWatch> {
        Ok(DirWatch)
    }
}

pub mod wide {
    use std::ffi::OsStr;
    use std::path::Path;

    pub fn wide<S: AsRef<OsStr>>(s: S) -> Vec<u16> {
        s.as_ref().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect()
    }
    pub fn from_wide(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }
    pub fn long_path(p: &Path) -> Vec<u16> { wide(p) }
    pub fn shell_name<S: AsRef<OsStr>>(s: S) -> Vec<u16> { wide(s) }
}

pub mod window {
    pub fn set_topmost(_hwnd: isize, _on: bool) -> anyhow::Result<()> { Ok(()) }
    pub fn is_topmost(_hwnd: isize) -> bool { false }
    pub fn app_in_front() -> bool { true }
    pub fn rect(_hwnd: isize) -> Option<([i32; 4], bool)> { None }
    pub fn place(_hwnd: isize, _r: [i32; 4]) {}
    pub fn place_quietly(_hwnd: isize, _r: [i32; 4]) {}
    pub fn other_window_at_cursor(_own: isize) -> bool { false }
    pub fn root_window_at(_own: isize, _x: i32, _y: i32) -> Option<(isize, (i32, i32))> { None }
    pub fn is_minimized(_hwnd: isize) -> bool { false }
    pub fn maximize(_hwnd: isize) {}
    pub fn set_min_size(_hwnd: isize, _size: Option<(u16, u16)>) {}
    pub fn set_app_id(_id: &str) {}
    pub fn set_rounded_no_border(_hwnd: isize) {}
    pub fn set_border_color(_hwnd: isize, _colorref: u32) {}
    pub fn set_dark_mode(_hwnd: isize, _dark: bool) {}
    pub fn set_system_corners(_hwnd: isize) {}
    pub fn set_small_corners(_hwnd: isize) {}
    pub fn set_round_corners(_hwnd: isize) {}
    pub fn set_owner(_hwnd: isize, _owner: isize) {}
    pub fn raise_above_owner(_hwnd: isize) {}
    pub fn owner_chain_topmost(_hwnd: isize) -> bool { false }
    pub fn enable(_hwnd: isize) {}
    pub fn hand_foreground(_owner: isize) -> (isize, bool) { (0, false) }
    pub fn bring_to_front(_hwnd: isize) {}
    pub fn bring_to_front_quietly(_hwnd: isize) {}
    pub fn is_foreground(_hwnd: isize) -> bool { true }
    pub fn screen_color(_hwnd: isize, _x: i32, _y0: i32, _y1: i32) -> Option<[u8; 3]> { None }
    pub fn describe(_hwnd: isize) -> String { String::new() }
    pub fn owner_of(_hwnd: isize) -> isize { 0 }
    pub fn is_above(_a: isize, _b: isize) -> Option<bool> { None }
    pub fn exists(_hwnd: isize) -> bool { false }
    pub fn foreground() -> isize { 0 }
    pub fn rect_of(_hwnd: isize) -> Option<[i32; 4]> { None }
    pub fn set_click_through(_hwnd: isize) {}
    pub fn set_cloaked(_hwnd: isize, _on: bool) {}
}
