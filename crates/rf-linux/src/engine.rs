//! Copy, move and delete on Linux: one engine behind `fileops` and `fastcopy`, with the progress, cancel, pause, speed limit,
//! conflict questions and undo records the Status Center expects of Windows' engines.
//!
//! A move on one file system is a rename (instant, whatever the size); across file systems it is a copy and then a delete of what was
//! copied whole. A copy keeps permissions and modification times, and copies symbolic links as links.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::fastcopy::{Conflict, Resolve};
use crate::fileops::{Tracker, Transfer};

const CHUNK: usize = 1 << 20;

#[derive(Default, Clone, Copy)]
struct Totals {
    files: u32,
    bytes: u64,
}

fn measure(p: &Path) -> Totals {
    let mut t = Totals::default();
    measure_into(p, &mut t);
    t
}

fn measure_into(p: &Path, t: &mut Totals) {
    let Ok(m) = std::fs::symlink_metadata(p) else { return };
    if m.is_dir() {
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.flatten() {
                measure_into(&e.path(), t);
            }
        }
    } else {
        t.files += 1;
        t.bytes += m.len();
    }
}

struct Run<'a> {
    t: &'a Tracker,
    total: Totals,
    done: Totals,
    started: Instant,
}

impl Run<'_> {
    /// Waits while paused; true once cancelled.
    fn stopped(&self) -> bool {
        while self.t.paused.load(Ordering::Relaxed) && !self.t.cancel.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
        }
        self.t.cancel.load(Ordering::Relaxed)
    }

    fn tell(&self, name: Option<&Path>) {
        let n = name.and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        (self.t.on_progress)(self.done.files, self.total.files.max(1), n);
        self.t.bytes.set(self.done.bytes, self.total.bytes);
    }

    /// Holds the speed limit (bytes per second, 0: none).
    fn throttle(&self) {
        let limit = self.t.limit.load(Ordering::Relaxed);
        if limit == 0 {
            return;
        }
        let due = Duration::from_secs_f64(self.done.bytes as f64 / limit as f64);
        let spent = self.started.elapsed();
        if due > spent {
            std::thread::sleep((due - spent).min(Duration::from_secs(1)));
        }
    }

    fn fail(&self, e: &std::io::Error, p: &Path) {
        self.t.failures.lock().unwrap_or_else(|e| e.into_inner()).push((e.raw_os_error().unwrap_or(0), Some(p.to_path_buf())));
    }
}

/// Sets a copy's modification and access times to the source's.
fn copy_times(meta: &std::fs::Metadata, dst: &Path) {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    let Ok(c) = std::ffi::CString::new(dst.as_os_str().as_bytes()) else { return };
    let ts = [
        libc::timespec { tv_sec: meta.atime() as _, tv_nsec: meta.atime_nsec() as _ },
        libc::timespec { tv_sec: meta.mtime() as _, tv_nsec: meta.mtime_nsec() as _ },
    ];
    unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), ts.as_ptr(), libc::AT_SYMLINK_NOFOLLOW) };
}

/// Copies one file in chunks (progress, cancel, the speed limit). `Ok(false)`: cancelled, the partial copy removed.
fn copy_file(run: &mut Run, src: &Path, dst: &Path, meta: &std::fs::Metadata) -> std::io::Result<bool> {
    let mut from = std::fs::File::open(src)?;
    let mut to = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(dst)?;
    let mut buf = vec![0u8; CHUNK];
    loop {
        if run.stopped() {
            drop(to);
            let _ = std::fs::remove_file(dst);
            return Ok(false);
        }
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        to.write_all(&buf[..n])?;
        run.done.bytes += n as u64;
        run.tell(Some(src));
        run.throttle();
    }
    to.flush()?;
    drop(to);
    let _ = std::fs::set_permissions(dst, meta.permissions());
    copy_times(meta, dst);
    run.done.files += 1;
    run.tell(Some(src));
    Ok(true)
}

/// Copies `src` to `dst`. `merge`: a folder already at `dst` takes the copy in, files in it with the same names replaced.
/// `Ok(false)`: cancelled. Errors on single items are noted in the tracker's failures and the rest goes on.
fn copy_tree(run: &mut Run, src: &Path, dst: &Path, merge: bool) -> std::io::Result<bool> {
    let meta = std::fs::symlink_metadata(src)?;
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(src)?;
        if merge && std::fs::symlink_metadata(dst).is_ok() {
            remove(dst)?;
        }
        std::os::unix::fs::symlink(target, dst)?;
        run.done.files += 1;
        run.tell(Some(src));
        return Ok(true);
    }
    if meta.is_dir() {
        match std::fs::create_dir(dst) {
            Ok(()) => {}
            Err(e) if merge && e.kind() == std::io::ErrorKind::AlreadyExists && dst.is_dir() => {}
            Err(e) => return Err(e),
        }
        for e in std::fs::read_dir(src)?.flatten() {
            if run.stopped() {
                return Ok(false);
            }
            let (s, d) = (e.path(), dst.join(e.file_name()));
            match copy_tree(run, &s, &d, merge) {
                Ok(true) => {}
                Ok(false) => return Ok(false),
                Err(err) => run.fail(&err, &s),
            }
        }
        let _ = std::fs::set_permissions(dst, meta.permissions());
        copy_times(&meta, dst);
        return Ok(true);
    }
    if merge && std::fs::symlink_metadata(dst).is_ok_and(|m| m.is_dir()) {
        remove(dst)?;
    }
    copy_file(run, src, dst, &meta)
}

/// Removes a file, a link or a whole folder.
pub fn remove(p: &Path) -> std::io::Result<()> {
    let m = std::fs::symlink_metadata(p)?;
    if m.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }
}

fn split_name(name: &str, is_dir: bool) -> (&str, &str) {
    match name.rsplit_once('.') {
        Some((s, e)) if !is_dir && !s.is_empty() => (s, e),
        _ => (name, ""),
    }
}

fn mtime(m: &std::fs::Metadata) -> Option<std::time::SystemTime> {
    m.modified().ok()
}

/// Copies or moves `sources` into `dest_dir`. `Ok(true)`: done; `Ok(false)`: cancelled (at a conflict question or meanwhile). What
/// was made is recorded in `tracker.results` as (source, made) pairs for the undo.
pub fn transfer(kind: Transfer, sources: &[PathBuf], dest_dir: &Path, tracker: &Tracker) -> anyhow::Result<bool> {
    anyhow::ensure!(dest_dir.is_dir(), "{} is not a folder", dest_dir.display());
    // where each source goes, and the names that are taken there
    let mut plan: Vec<(PathBuf, PathBuf, bool)> = Vec::new(); // (source, target, merge)
    let mut conflicts: Vec<Conflict> = Vec::new();
    let mut conflicted: Vec<usize> = Vec::new();
    for src in sources {
        let Some(name) = src.file_name() else { continue };
        let smeta = std::fs::symlink_metadata(src).map_err(|e| anyhow::anyhow!("{}: {e}", src.display()))?;
        if smeta.is_dir() && dest_dir.starts_with(src) {
            anyhow::bail!("{} can't go into a folder inside itself", src.display());
        }
        let target = dest_dir.join(name);
        if target == *src {
            if kind == Transfer::Move {
                continue; // already there
            }
            // a copy into its own folder: "name (2)"
            let n = name.to_string_lossy();
            let (stem, ext) = split_name(&n, smeta.is_dir());
            plan.push((src.clone(), crate::fileops::unique_name(dest_dir, stem, ext), false));
            continue;
        }
        if let Ok(dmeta) = std::fs::symlink_metadata(&target) {
            conflicted.push(plan.len());
            conflicts.push(Conflict {
                src: src.clone(),
                dst: target.clone(),
                src_dir: smeta.is_dir(),
                dst_dir: dmeta.is_dir(),
                src_size: if smeta.is_dir() { 0 } else { smeta.len() },
                dst_size: if dmeta.is_dir() { 0 } else { dmeta.len() },
                src_time: mtime(&smeta),
                dst_time: mtime(&dmeta),
            });
        }
        plan.push((src.clone(), target, false));
    }
    if !conflicts.is_empty() {
        let answers = match &tracker.ask {
            Some(ask) => match ask(&conflicts) {
                Some(a) => a,
                None => return Ok(false),
            },
            None => vec![Resolve::KeepBoth; conflicts.len()],
        };
        let mut drop_ix = Vec::new();
        for ((ix, c), answer) in conflicted.iter().zip(&conflicts).zip(answers) {
            let entry = &mut plan[*ix];
            match answer {
                Resolve::Skip => drop_ix.push(*ix),
                Resolve::Replace => {
                    if c.src_dir && c.dst_dir {
                        entry.2 = true;
                    } else {
                        // (the old one goes only once the new one is in: see below)
                        entry.2 = false;
                    }
                }
                Resolve::KeepBoth => {
                    let n = c.dst.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let (stem, ext) = split_name(&n, c.src_dir);
                    entry.1 = crate::fileops::unique_name(dest_dir, stem, ext);
                }
                Resolve::As(name) => {
                    let (stem, ext) = split_name(&name, c.src_dir);
                    entry.1 = crate::fileops::unique_name(dest_dir, stem, ext);
                }
            }
        }
        for ix in drop_ix.into_iter().rev() {
            plan.remove(ix);
        }
    }

    let mut total = Totals::default();
    for (s, ..) in &plan {
        let m = measure(s);
        total.files += m.files;
        total.bytes += m.bytes;
    }
    let mut run = Run { t: tracker, total, done: Totals::default(), started: Instant::now() };
    run.tell(None);
    let mut first_error: Option<anyhow::Error> = None;
    for (src, target, merge) in plan {
        if run.stopped() {
            return Ok(false);
        }
        // a replaced item that is not a merge: the new one is put beside it first and then takes its name
        let replacing = !merge && std::fs::symlink_metadata(&target).is_ok();
        let made = if replacing {
            let n = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            target.with_file_name(format!(".{n}.rf-part-{}", std::process::id()))
        } else {
            target.clone()
        };
        let result: std::io::Result<bool> = (|| {
            if kind == Transfer::Move && !merge {
                match std::fs::rename(&src, &made) {
                    Ok(()) => {
                        let m = measure(&made);
                        run.done.files += m.files;
                        run.done.bytes += m.bytes;
                        run.tell(Some(&src));
                        return Ok(true);
                    }
                    // another file system: copied, then the source removed
                    Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {}
                    Err(e) => return Err(e),
                }
            }
            let failures_before = tracker.failures.lock().map(|f| f.len()).unwrap_or(0);
            if !copy_tree(&mut run, &src, &made, merge)? {
                if !merge {
                    let _ = remove(&made);
                }
                return Ok(false);
            }
            // a move removes the source only when every part of it arrived
            let whole = tracker.failures.lock().map(|f| f.len()).unwrap_or(0) == failures_before;
            if kind == Transfer::Move && whole {
                remove(&src)?;
            }
            Ok(true)
        })();
        match result {
            Ok(true) => {
                if replacing {
                    if let Err(e) = remove(&target).and_then(|()| std::fs::rename(&made, &target)) {
                        run.fail(&e, &target);
                        first_error.get_or_insert_with(|| anyhow::anyhow!("{}: {e}", target.display()));
                        continue;
                    }
                }
                tracker.results.lock().unwrap_or_else(|e| e.into_inner()).push((src, target));
            }
            Ok(false) => return Ok(false),
            Err(e) => {
                run.fail(&e, &src);
                first_error.get_or_insert_with(|| anyhow::anyhow!("{}: {e}", src.display()));
            }
        }
    }
    let failures = tracker.failures.lock().map(|f| f.len()).unwrap_or(0);
    match first_error {
        Some(e) => Err(e),
        None if failures > 0 => anyhow::bail!("{failures} item(s) could not be copied"),
        None => Ok(true),
    }
}

/// Deletes `paths`: for good, or into the trash (then (original, in the trash) pairs go to `tracker.results` for the undo).
pub fn delete(paths: &[PathBuf], permanent: bool, tracker: &Tracker) -> anyhow::Result<bool> {
    let total = paths.len() as u32;
    let mut first_error: Option<anyhow::Error> = None;
    for (i, p) in paths.iter().enumerate() {
        while tracker.paused.load(Ordering::Relaxed) && !tracker.cancel.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
        }
        if tracker.cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        (tracker.on_progress)(i as u32, total, p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let r = if permanent { remove(p).map(|()| None) } else { crate::trash::trash(p).map(Some) };
        match r {
            Ok(Some(bin)) => tracker.results.lock().unwrap_or_else(|e| e.into_inner()).push((p.clone(), bin)),
            Ok(None) => {}
            Err(e) => {
                tracker.failures.lock().unwrap_or_else(|e| e.into_inner()).push((e.raw_os_error().unwrap_or(0), Some(p.clone())));
                first_error.get_or_insert_with(|| anyhow::anyhow!("{}: {e}", p.display()));
            }
        }
    }
    (tracker.on_progress)(total, total, None);
    match first_error {
        Some(e) => Err(e),
        None => Ok(true),
    }
}

/// A tracker for the calls that have none (no progress shown, no cancel).
pub fn quiet_tracker() -> Tracker {
    Tracker::new(Box::new(|_, _, _| {}), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rf-engine-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn copies_a_folder_with_its_files_and_links() {
        let d = tmp("copy");
        let src = d.join("src");
        std::fs::create_dir_all(src.join("inner")).unwrap();
        std::fs::write(src.join("a.txt"), b"hello").unwrap();
        std::fs::write(src.join("inner").join("b.bin"), vec![7u8; 3 * CHUNK + 5]).unwrap();
        std::os::unix::fs::symlink("a.txt", src.join("link")).unwrap();
        let dest = d.join("dest");
        std::fs::create_dir_all(&dest).unwrap();
        let t = quiet_tracker();
        assert!(transfer(Transfer::Copy, &[src.clone()], &dest, &t).unwrap());
        assert_eq!(std::fs::read(dest.join("src/a.txt")).unwrap(), b"hello");
        assert_eq!(std::fs::metadata(dest.join("src/inner/b.bin")).unwrap().len(), (3 * CHUNK + 5) as u64);
        assert_eq!(std::fs::read_link(dest.join("src/link")).unwrap(), PathBuf::from("a.txt"));
        assert_eq!(t.results.lock().unwrap().as_slice(), &[(src.clone(), dest.join("src"))]);
        // copied again into the same place: no question asked here, so both are kept
        assert!(transfer(Transfer::Copy, &[src.clone()], &dest, &quiet_tracker()).unwrap());
        assert!(dest.join("src (2)").is_dir());
        // a copy into its own folder
        assert!(transfer(Transfer::Copy, &[src.join("a.txt")], &src, &quiet_tracker()).unwrap());
        assert!(src.join("a (2).txt").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn moves_and_replaces_when_asked() {
        let d = tmp("move");
        std::fs::create_dir_all(d.join("to")).unwrap();
        std::fs::write(d.join("f.txt"), b"new").unwrap();
        std::fs::write(d.join("to/f.txt"), b"old").unwrap();
        let mut t = quiet_tracker();
        t.ask = Some(Box::new(|c: &[Conflict]| Some(vec![Resolve::Replace; c.len()])));
        assert!(transfer(Transfer::Move, &[d.join("f.txt")], &d.join("to"), &t).unwrap());
        assert!(!d.join("f.txt").exists());
        assert_eq!(std::fs::read(d.join("to/f.txt")).unwrap(), b"new");
        // a cancelled question changes nothing
        std::fs::write(d.join("g.txt"), b"1").unwrap();
        std::fs::write(d.join("to/g.txt"), b"2").unwrap();
        let mut t = quiet_tracker();
        t.ask = Some(Box::new(|_: &[Conflict]| None));
        assert!(!transfer(Transfer::Move, &[d.join("g.txt")], &d.join("to"), &t).unwrap());
        assert!(d.join("g.txt").exists());
        // a folder can't go into itself
        std::fs::create_dir_all(d.join("to/sub")).unwrap();
        assert!(transfer(Transfer::Move, &[d.join("to")], &d.join("to/sub"), &quiet_tracker()).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn deletes_for_good() {
        let d = tmp("delete");
        std::fs::create_dir_all(d.join("x/y")).unwrap();
        std::fs::write(d.join("x/y/z"), b"1").unwrap();
        assert!(delete(&[d.join("x")], true, &quiet_tracker()).unwrap());
        assert!(!d.join("x").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
