use std::{env, fs, io, path::{Path, PathBuf}, process::Command};
use std::os::unix::{ffi::OsStrExt, fs::symlink};

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
pub static CANCEL: AtomicBool = AtomicBool::new(false);
pub static COPIED: AtomicU64 = AtomicU64::new(0);
pub static TOTAL: AtomicU64 = AtomicU64::new(0);

pub fn size_of(p: &Path) -> u64 {
    match p.symlink_metadata() {
        Ok(m) if m.is_dir() => fs::read_dir(p).map(|r| r.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

fn check_cancel() -> io::Result<()> {
    if CANCEL.load(Relaxed) { Err(io::Error::other("Cancelled")) } else { Ok(()) }
}

fn copy_file(src: &Path, dst: &Path) -> io::Result<()> {
    use io::Read;
    let mut from = fs::File::open(src)?;
    let mut to = fs::OpenOptions::new().write(true).create_new(true).open(dst)?;
    loop {
        check_cancel()?;
        let n = io::copy(&mut (&mut from).take(4 << 20), &mut to)?;
        if n == 0 { break; }
        COPIED.fetch_add(n, Relaxed);
    }
    to.set_permissions(from.metadata()?.permissions())
}

#[derive(Clone, Debug)]
pub enum OpEntry {
    Moved { from: PathBuf, to: PathBuf },
    Copied { from: PathBuf, created: PathBuf },
    Trashed { orig: PathBuf, trashed: PathBuf, info: PathBuf },
    Renamed { from: PathBuf, to: PathBuf },
}

pub fn is_protected_path(p: &Path) -> bool {
    let home = PathBuf::from(env::var("HOME").unwrap_or_default());
    ["/", "/bin", "/boot", "/dev", "/etc", "/home", "/lib", "/proc", "/root", "/sbin", "/sys", "/usr", "/var"]
        .iter().any(|x| p == Path::new(x))
        || p == home || p == home.join(".config") || p == home.join(".local")
}

// Unlike exists(), this also sees broken symlinks
fn present(p: &Path) -> bool { p.symlink_metadata().is_ok() }

fn unique_dest(dir: &Path, src: &Path) -> PathBuf {
    let name = src.file_name().unwrap_or_default();
    let mut cand = dir.join(name);
    let stem = Path::new(name).file_stem().unwrap_or(name).to_string_lossy();
    let ext = Path::new(name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut i = 2;
    while present(&cand) {
        cand = dir.join(format!("{stem} ({i}){ext}"));
        i += 1;
    }
    cand
}

fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    check_cancel()?;
    let kind = src.symlink_metadata()?.file_type();
    if kind.is_symlink() {
        symlink(fs::read_link(src)?, dst)
    } else if kind.is_dir() {
        fs::create_dir(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
        fs::set_permissions(dst, src.metadata()?.permissions())
    } else if kind.is_file() {
        copy_file(src, dst)
    } else {
        Err(io::Error::new(io::ErrorKind::Unsupported, "cannot copy special file"))
    }
}

fn remove_any(p: &Path) -> io::Result<()> {
    if p.symlink_metadata()?.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }
}

fn copy_new(src: &Path, dst: &Path) -> Result<(), String> {
    if present(dst) { return Err(format!("Already exists: {}", dst.display())); }
    if src.symlink_metadata().map_err(|e| e.to_string())?.is_dir() {
        let real_src = src.canonicalize().map_err(|e| e.to_string())?;
        let real_parent = dst.parent().ok_or("No parent")?.canonicalize().map_err(|e| e.to_string())?;
        if real_parent.starts_with(&real_src) { return Err("Cannot put a folder inside itself".into()); }
    }
    copy_recursive(src, dst).map_err(|e| { let _ = remove_any(dst); e.to_string() })
}

fn move_path(src: &Path, dst: &Path) -> Result<(), String> {
    if present(dst) { return Err(format!("Already exists: {}", dst.display())); }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(18) => { // different drive
            copy_new(src, dst)?;
            remove_any(src).map_err(|e| format!("Copied, but could not remove original: {e}"))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn finish(ops: Vec<OpEntry>, errs: Vec<String>) -> Result<Vec<OpEntry>, String> {
    if ops.is_empty() && !errs.is_empty() { Err(errs.join("; ")) } else { Ok(ops) }
}

fn write_info(info: &Path, orig: &Path) -> io::Result<()> {
    let path: String = orig.as_os_str().as_bytes().iter().map(|&b| {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() }
        else { format!("%{b:02X}") }
    }).collect();
    let out = Command::new("date").arg("+%Y-%m-%dT%H:%M:%S").output()?;
    let date = String::from_utf8_lossy(&out.stdout);
    fs::write(info, format!("[Trash Info]\nPath={path}\nDeletionDate={}\n", date.trim()))
}

pub fn safe_trash(paths: &[PathBuf]) -> Result<Vec<OpEntry>, String> {
    let base = PathBuf::from(env::var("HOME").map_err(|e| e.to_string())?).join(".local/share/Trash");
    let (files, infos) = (base.join("files"), base.join("info"));
    fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    fs::create_dir_all(&infos).map_err(|e| e.to_string())?;
    let (mut ops, mut errs) = (Vec::new(), Vec::new());
    for src in paths {
        if is_protected_path(src) { errs.push(format!("Protected: {}", src.display())); continue; }
        let trashed = unique_dest(&files, src);
        let mut name = trashed.file_name().unwrap_or_default().to_os_string();
        name.push(".trashinfo");
        let info = infos.join(name);
        match write_info(&info, src).and_then(|_| fs::rename(src, &trashed)) {
            Ok(()) => ops.push(OpEntry::Trashed { orig: src.clone(), trashed, info }),
            Err(e) => { let _ = fs::remove_file(&info); errs.push(format!("{}: {e}", src.display())); }
        }
    }
    finish(ops, errs)
}

pub fn safe_move(paths: &[PathBuf], dir: &Path) -> Result<Vec<OpEntry>, String> {
    if !dir.is_dir() { return Err("Destination is not a directory".into()); }
    let (mut ops, mut errs) = (Vec::new(), Vec::new());
    for src in paths {
        if is_protected_path(src) { errs.push(format!("Protected: {}", src.display())); continue; }
        if src.parent() == Some(dir) { continue; }
        let to = unique_dest(dir, src);
        match move_path(src, &to) {
            Ok(()) => ops.push(OpEntry::Moved { from: src.clone(), to }),
            Err(e) => errs.push(e),
        }
    }
    finish(ops, errs)
}

pub fn safe_copy(paths: &[PathBuf], dir: &Path) -> Result<Vec<OpEntry>, String> {
    if !dir.is_dir() { return Err("Destination is not a directory".into()); }
    let (mut ops, mut errs) = (Vec::new(), Vec::new());
    for src in paths {
        let created = unique_dest(dir, src);
        match copy_new(src, &created) {
            Ok(()) => ops.push(OpEntry::Copied { from: src.clone(), created }),
            Err(e) => errs.push(e),
        }
    }
    finish(ops, errs)
}

pub fn paste(srcs: &[PathBuf], dir: &Path, cut: bool) -> (Vec<OpEntry>, Vec<String>) {
    let (mut ops, mut errs) = (Vec::new(), Vec::new());
    for src in srcs {
        if CANCEL.load(Relaxed) { errs.push("Cancelled".into()); break; }
        let one = std::slice::from_ref(src);
        match if cut { safe_move(one, dir) } else { safe_copy(one, dir) } {
            Ok(done) => ops.extend(done),
            Err(e) => errs.push(e),
        }
    }
    (ops, errs)
}

pub fn safe_rename(src: &Path, new_name: &str) -> Result<OpEntry, String> {
    if is_protected_path(src) { return Err("Protected path blocked".into()); }
    if new_name.is_empty() || new_name.contains('/') { return Err("Invalid filename".into()); }
    let dst = src.parent().ok_or("No parent directory")?.join(new_name);
    move_path(src, &dst)?;
    Ok(OpEntry::Renamed { from: src.to_path_buf(), to: dst })
}

pub fn undo_batch(batch: &[OpEntry]) -> Result<usize, String> {
    let mut count = 0;
    for op in batch.iter().rev() {
        match op {
            OpEntry::Moved { from, to } | OpEntry::Renamed { from, to } => {
                if present(to) && !present(from) { move_path(to, from)?; count += 1; }
            }
            OpEntry::Copied { created, .. } => {
                if present(created) { safe_trash(std::slice::from_ref(created))?; count += 1; }
            }
            OpEntry::Trashed { orig, trashed, info } => {
                if present(trashed) && !present(orig) {
                    move_path(trashed, orig)?;
                    let _ = fs::remove_file(info);
                    count += 1;
                }
            }
        }
    }
    Ok(count)
}

pub fn redo_batch(batch: &[OpEntry]) -> Result<usize, String> {
    let mut count = 0;
    for op in batch {
        match op {
            OpEntry::Moved { from, to } | OpEntry::Renamed { from, to } => {
                if present(from) && !present(to) { move_path(from, to)?; count += 1; }
            }
            OpEntry::Copied { from, created } => {
                if present(from) && !present(created) { copy_new(from, created)?; count += 1; }
            }
            OpEntry::Trashed { orig, trashed, info } => {
                if present(orig) && !present(trashed) {
                    write_info(info, orig).map_err(|e| e.to_string())?;
                    fs::rename(orig, trashed).map_err(|e| e.to_string())?;
                    count += 1;
                }
            }
        }
    }
    Ok(count)
}
