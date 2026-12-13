//! The desktop's trash, as the freedesktop.org Trash specification has it: `$XDG_DATA_HOME/Trash` for the home file system, and
//! `$topdir/.Trash-$uid` on every other one (USB disks, other partitions), so that putting an item there is a rename and never a
//! copy. Each item is `files/<name>` with `info/<name>.trashinfo` beside it, holding where it came from and when; KDE's Dolphin,
//! GNOME's Files and the trash:/ of both read the same folders, so an item deleted here shows in theirs and the other way round.

use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

use crate::recycle::{RecycleItem, Restored};

fn uid() -> u32 {
    unsafe { libc::getuid() }
}

/// The home trash: `$XDG_DATA_HOME/Trash`, else `~/.local/share/Trash`.
pub fn home_trash() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    data.join("Trash")
}

fn dev_of(p: &Path) -> Option<u64> {
    std::fs::symlink_metadata(p).ok().map(|m| m.dev())
}

/// The nearest existing folder at or above `p` (the home trash may not exist yet).
fn existing(p: &Path) -> PathBuf {
    let mut cur = p.to_path_buf();
    while !cur.exists() {
        match cur.parent() {
            Some(up) => cur = up.to_path_buf(),
            None => break,
        }
    }
    cur
}

/// The top folder of the file system `p` is on: the highest folder above it on the same device.
fn topdir(p: &Path) -> Option<PathBuf> {
    let dev = dev_of(p)?;
    let mut top = if p.is_dir() { p.to_path_buf() } else { p.parent()?.to_path_buf() };
    while let Some(up) = top.parent() {
        if dev_of(up) != Some(dev) {
            break;
        }
        top = up.to_path_buf();
    }
    Some(top)
}

fn make_dir(p: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(p)
}

/// The trash an item goes to: the home trash when it is on the home file system, else its own file system's `.Trash-$uid`.
fn trash_for(path: &Path) -> std::io::Result<PathBuf> {
    let home = home_trash();
    let item_dev = dev_of(path).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "the item is not there"))?;
    if dev_of(&existing(&home)) == Some(item_dev) {
        return Ok(home);
    }
    let top = topdir(path).ok_or_else(|| std::io::Error::other("no top folder for the item"))?;
    Ok(top.join(format!(".Trash-{}", uid())))
}

/// Every trash folder there is now: the home one and those on the mounted file systems.
pub fn trash_dirs() -> Vec<PathBuf> {
    let mut out = vec![home_trash()];
    let me = uid();
    for d in crate::drives::list_drives() {
        for t in [d.root.join(format!(".Trash-{me}")), d.root.join(".Trash").join(me.to_string())] {
            if t.join("info").is_dir() && !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}

/// Percent-encodes a path for a `.trashinfo` (RFC 2396 escaping, `/` kept).
fn encode(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut s = String::new();
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~!*'()".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

fn decode(s: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or(()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    PathBuf::from(std::ffi::OsString::from_vec(out))
}

/// Puts `path` in the trash; returns where it now is (`…/Trash/files/<name>`).
pub fn trash(path: &Path) -> std::io::Result<PathBuf> {
    let abs = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir()?.join(path) };
    let dir = trash_for(&abs)?;
    let (files, info) = (dir.join("files"), dir.join("info"));
    make_dir(&files)?;
    make_dir(&info)?;
    let base = abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "item".into());
    let date = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
    for n in 1..10_000u32 {
        let name = if n == 1 { base.clone() } else { format!("{base}.{n}") };
        let info_path = info.join(format!("{name}.trashinfo"));
        let target = files.join(&name);
        if target.symlink_metadata().is_ok() {
            continue;
        }
        // the info file first, made only if it is not there: it holds the name against another program trashing at the same moment
        let mut f = match std::fs::OpenOptions::new().write(true).create_new(true).open(&info_path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        f.write_all(format!("[Trash Info]\nPath={}\nDeletionDate={date}\n", encode(&abs)).as_bytes())?;
        drop(f);
        return match std::fs::rename(&abs, &target) {
            Ok(()) => Ok(target),
            Err(e) => {
                let _ = std::fs::remove_file(&info_path);
                Err(e)
            }
        };
    }
    Err(std::io::Error::other("no free name in the trash"))
}

/// The `.trashinfo` that goes with an item in a trash's `files/`.
fn info_of(item: &Path) -> Option<PathBuf> {
    let name = item.file_name()?;
    let dir = item.parent()?.parent()?;
    Some(dir.join("info").join(format!("{}.trashinfo", name.to_string_lossy())))
}

/// (original path, deletion time in Unix ms) from a `.trashinfo`; a relative path is relative to the trash's top folder.
fn read_info(info: &Path, trash_dir: &Path) -> Option<(PathBuf, i64)> {
    let text = std::fs::read_to_string(info).ok()?;
    let mut path = None;
    let mut ms = 0;
    for line in text.lines() {
        if let Some(p) = line.strip_prefix("Path=") {
            let p = decode(p.trim());
            path = Some(if p.is_absolute() { p } else { trash_dir.parent().map(|t| t.join(&p)).unwrap_or(p) });
        } else if let Some(d) = line.strip_prefix("DeletionDate=") {
            if let Ok(t) = chrono::NaiveDateTime::parse_from_str(d.trim(), "%Y-%m-%dT%H:%M:%S") {
                ms = t.and_local_timezone(chrono::Local).single().map_or(0, |t| t.timestamp_millis());
            }
        }
    }
    Some((path?, ms))
}

fn size_of(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if !m.is_dir() {
        return m.len();
    }
    std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0)
}

/// What is in every trash.
pub fn list() -> Vec<RecycleItem> {
    let mut out = Vec::new();
    for dir in trash_dirs() {
        let Ok(rd) = std::fs::read_dir(dir.join("info")) else { continue };
        for e in rd.flatten() {
            let info = e.path();
            let Some(stem) = info.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".trashinfo")) else { continue };
            let item = dir.join("files").join(stem);
            let Ok(meta) = std::fs::symlink_metadata(&item) else { continue };
            let Some((orig, ms)) = read_info(&info, &dir) else { continue };
            out.push(RecycleItem {
                name: orig.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| stem.to_string()),
                original_location: orig.parent().map(|p| p.display().to_string()).unwrap_or_default(),
                deleted_ms: ms,
                size: size_of(&item),
                parsing_path: item.display().to_string(),
                is_dir: meta.is_dir(),
            });
        }
    }
    out.sort_by(|a, b| b.deleted_ms.cmp(&a.deleted_ms));
    out
}

/// Takes one item out of the trash for good.
pub fn delete_item(item: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(item)?;
    if meta.is_dir() { std::fs::remove_dir_all(item)? } else { std::fs::remove_file(item)? }
    if let Some(info) = info_of(item) {
        let _ = std::fs::remove_file(info);
    }
    Ok(())
}

/// Puts trashed items back where they came from; a name taken there meanwhile gets " (2)" and so on.
pub fn restore(items: &[RecycleItem]) -> anyhow::Result<()> {
    let mut failed = Vec::new();
    for it in items {
        let item = PathBuf::from(&it.parsing_path);
        let Some(info) = info_of(&item) else { continue };
        let Some(dir) = item.parent().and_then(Path::parent) else { continue };
        let Some((mut orig, _)) = read_info(&info, dir) else { continue };
        if orig.symlink_metadata().is_ok() {
            let parent = orig.parent().map(Path::to_path_buf).unwrap_or_default();
            let (stem, ext) = split_name(&it.name);
            orig = crate::fileops::unique_name(&parent, stem, ext);
        }
        if let Some(p) = orig.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        match std::fs::rename(&item, &orig) {
            Ok(()) => {
                let _ = std::fs::remove_file(&info);
            }
            Err(e) => failed.push(format!("{}: {e}", it.name)),
        }
    }
    if failed.is_empty() { Ok(()) } else { anyhow::bail!("could not restore {}", failed.join(", ")) }
}

fn split_name(name: &str) -> (&str, &str) {
    match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, e),
        _ => (name, ""),
    }
}

/// The undo of our own delete: (original path, path in the trash) pairs back where they were.
pub fn restore_moved(pairs: &[(PathBuf, PathBuf)], cancel: &dyn Fn() -> bool) -> Restored {
    let mut out = Restored::default();
    for (orig, bin) in pairs {
        if cancel() {
            break;
        }
        if std::fs::symlink_metadata(bin).is_err() {
            out.gone += 1;
            continue;
        }
        if std::fs::symlink_metadata(orig).is_ok() {
            out.taken.push((orig.clone(), bin.clone()));
            continue;
        }
        if let Some(p) = orig.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if std::fs::rename(bin, orig).is_ok() {
            if let Some(info) = info_of(bin) {
                let _ = std::fs::remove_file(info);
            }
            out.done += 1;
        } else {
            out.taken.push((orig.clone(), bin.clone()));
        }
    }
    out
}

pub fn in_bin(path: &Path) -> bool {
    trash_dirs().iter().any(|t| path.starts_with(t.join("files")))
}

/// Empties every trash.
pub fn empty() -> anyhow::Result<()> {
    for dir in trash_dirs() {
        for sub in ["files", "info"] {
            if let Ok(rd) = std::fs::read_dir(dir.join(sub)) {
                for e in rd.flatten() {
                    let p = e.path();
                    let _ = if p.symlink_metadata().is_ok_and(|m| m.is_dir()) { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
                }
            }
        }
        let _ = std::fs::remove_file(dir.join("directorysizes"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_survive_the_info_file() {
        let p = Path::new("/home/a b/ç%x.txt");
        assert_eq!(decode(&encode(p)), p);
        assert_eq!(encode(Path::new("/a b")), "/a%20b");
    }

    #[test]
    fn an_item_goes_to_the_trash_and_back() {
        let tmp = std::env::temp_dir().join(format!("rf-trash-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("data")).unwrap();
        // SAFETY: tests in this module run with their own data folder; nothing else in the process reads XDG_DATA_HOME meanwhile
        unsafe { std::env::set_var("XDG_DATA_HOME", tmp.join("share")) };
        std::fs::create_dir_all(tmp.join("share")).unwrap();
        let f = tmp.join("data").join("note.txt");
        std::fs::write(&f, b"hi").unwrap();
        let bin = trash(&f).unwrap();
        assert!(!f.exists() && bin.exists());
        assert!(in_bin(&bin));
        let items = list();
        assert!(items.iter().any(|i| i.name == "note.txt" && i.size == 2));
        let r = restore_moved(&[(f.clone(), bin.clone())], &|| false);
        assert_eq!(r.done, 1);
        assert!(f.exists() && !bin.exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
