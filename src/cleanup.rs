//! Conservative cleanup of temporary files that can be shown to be disposable.
//!
//! Three rules make this safe to run against a real profile:
//! * only the top level of the user's Temp folder is listed,
//! * system, program, and program-data locations are refused before anything is read,
//! * every removal goes through the shell with `FOF_ALLOWUNDO`, so files land in the Recycle Bin.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime},
};

/// Upper bound on listed files, so a huge Temp folder cannot exhaust memory or the UI.
pub const MAX_CANDIDATES: usize = 4000;
pub const DEFAULT_MIN_AGE_DAYS: u64 = 7;
const BATCH: usize = 64;

/// Shell flags: undoable, silent, no dialogs, never follow a reparse point.
const FLAG_ALLOW_UNDO: u16 = 64;
const FLAG_SILENT: u16 = 4;
const FLAG_NO_CONFIRMATION: u16 = 16;
const FLAG_NO_ERROR_UI: u16 = 1024;
const FLAG_NO_RECURSE_REPARSE: u16 = 32768;
const FLAG_NO_RECURSION: u16 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    TempFile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    pub bytes: u64,
    pub modified: Option<SystemTime>,
    pub category: Category,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skipped {
    pub too_young: u64,
    pub not_matching: u64,
    pub links: u64,
    pub unreadable: u64,
    pub capped: bool,
}

#[derive(Clone, Debug)]
pub struct Summary {
    pub root: PathBuf,
    pub at: SystemTime,
    pub min_age_days: u64,
    pub candidates: Vec<Candidate>,
    pub bytes_total: u64,
    pub skipped: Skipped,
    pub warnings: Vec<String>,
}

impl Summary {
    /// Bytes that can be recovered if every selected file is really recycled.
    pub fn selected_bytes(&self, selected: &[PathBuf]) -> u64 {
        self.candidates
            .iter()
            .filter(|candidate| selected.contains(&candidate.path))
            .map(|candidate| candidate.bytes)
            .fold(0u64, u64::saturating_add)
    }

    pub fn is_selected(&self, path: &Path, selected: &[PathBuf]) -> bool {
        selected.iter().any(|candidate| candidate == path)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub recycled: Vec<PathBuf>,
    pub recycled_bytes: u64,
    pub failures: Vec<(PathBuf, String)>,
    pub cancelled: bool,
}

/// The Windows per-user Temp folder.
#[cfg(windows)]
pub fn temp_root() -> io::Result<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::Storage::FileSystem::GetTempPathW;

    let mut buffer = vec![0u16; 32_768];
    let length = unsafe { GetTempPathW(buffer.len() as u32, buffer.as_mut_ptr()) };
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    let end = buffer[..length as usize]
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(length as usize);
    Ok(PathBuf::from(OsString::from_wide(&buffer[..end])))
}

#[cfg(not(windows))]
pub fn temp_root() -> io::Result<PathBuf> {
    let path = std::env::temp_dir();
    if path.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No temporary folder is configured",
        ));
    }
    Ok(path)
}

/// Resolves a folder and refuses anything inside a protected Windows location.
pub fn guard_root(root: &Path) -> Result<PathBuf, String> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| format!("{} could not be read or inspected: {error}", root.display()))?;
    if metadata.file_type().is_symlink() || crate::junction::is_reparse_point(&metadata) {
        return Err(format!(
            "{} is a symbolic link or junction; choose the actual temporary folder.",
            root.display()
        ));
    }
    if !metadata.is_dir() {
        return Err(format!("{} is not a folder.", root.display()));
    }
    let resolved = fs::canonicalize(root)
        .map_err(|error| format!("{} could not be read: {error}", root.display()))?;
    if resolved.parent().is_none() {
        return Err(format!(
            "{} is a drive root; DiskPilot only cleans a dedicated temporary folder.",
            display_path(&resolved)
        ));
    }
    for variable in [
        "WINDIR",
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
    ] {
        let Some(value) = std::env::var_os(variable) else {
            continue;
        };
        let Ok(protected) = fs::canonicalize(PathBuf::from(value)) else {
            continue;
        };
        if within(&resolved, &protected) {
            return Err(format!(
                "{} is inside the Windows location {}, which DiskPilot never cleans.",
                display_path(&resolved),
                display_path(&protected)
            ));
        }
    }
    // Keep the plain form: a `\\?\C:\...` prefix never compares equal to the plain paths
    // that the file list and the confirmation dialog work with.
    Ok(strip_verbatim(resolved))
}

fn strip_verbatim(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(stripped) => PathBuf::from(stripped),
        None => path,
    }
}

/// Case-insensitive containment compared component by component, not as a string prefix.
fn within(child: &Path, parent: &Path) -> bool {
    let mut child = child.components();
    let mut parent = parent.components();
    loop {
        match (parent.next(), child.next()) {
            (None, _) => return true,
            (Some(left), Some(right)) if same_component(left, right) => {}
            _ => return false,
        }
    }
}

fn same_component(left: std::path::Component<'_>, right: std::path::Component<'_>) -> bool {
    let left = left.as_os_str();
    let right = right.as_os_str();
    if left == right {
        return true;
    }
    #[cfg(windows)]
    {
        left.to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Drops the verbatim `\\?\` prefix that canonicalize adds, for readable messages.
fn display_path(path: &Path) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_owned()
}

/// Names that can be treated as disposable temporary data.
pub fn is_disposable_name(path: &Path) -> bool {
    let Some(name) = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
    else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if lower.is_empty() || lower.starts_with("~$") {
        return false;
    }
    let extension = Path::new(&lower)
        .extension()
        .map(|extension| extension.to_string_lossy().into_owned());
    matches!(extension.as_deref(), Some("tmp") | Some("temp"))
        || (extension.is_none() && lower.starts_with("tmp"))
}

/// A file whose timestamp cannot be read is not provably old, so it stays untouched.
fn old_enough(modified: Option<SystemTime>, limit: SystemTime) -> bool {
    modified.is_some_and(|modified| modified <= limit)
}

fn inspect(path: &Path, category: Category, limit: SystemTime, summary: &mut Summary) -> bool {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => {
            summary.skipped.unreadable += 1;
            return true;
        }
    };
    if crate::junction::is_reparse_point(&metadata) || metadata.file_type().is_symlink() {
        summary.skipped.links += 1;
        return true;
    }
    if !metadata.is_file() {
        return true;
    }
    if !is_disposable_name(path) {
        summary.skipped.not_matching += 1;
        return true;
    }
    let modified = metadata.modified().ok();
    if !old_enough(modified, limit) {
        summary.skipped.too_young += 1;
        return true;
    }
    if summary.candidates.len() >= MAX_CANDIDATES {
        summary.skipped.capped = true;
        return false;
    }
    let bytes = metadata.len();
    summary.bytes_total = summary.bytes_total.saturating_add(bytes);
    summary.candidates.push(Candidate {
        path: path.to_path_buf(),
        bytes,
        modified,
        category,
    });
    true
}

/// Lists disposable files without opening any of them.
pub fn scan(root: &Path, min_age_days: u64, cancel: &AtomicBool) -> Result<Summary, String> {
    let root = guard_root(root)?;
    let now = SystemTime::now();
    let limit = now
        .checked_sub(Duration::from_secs(min_age_days.saturating_mul(86_400)))
        .unwrap_or(now);
    let mut summary = Summary {
        root: root.clone(),
        at: now,
        min_age_days,
        candidates: Vec::new(),
        bytes_total: 0,
        skipped: Skipped::default(),
        warnings: Vec::new(),
    };

    let entries = fs::read_dir(&root)
        .map_err(|error| format!("{} could not be listed: {error}", display_path(&root)))?;
    let mut stop = false;
    for entry in entries {
        if cancel.load(Ordering::Relaxed) {
            summary
                .warnings
                .push("The scan was cancelled; this list is partial.".to_owned());
            break;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                summary.skipped.unreadable += 1;
                summary
                    .warnings
                    .push(format!("A temporary item could not be inspected: {error}"));
                continue;
            }
        };
        if !inspect(&entry.path(), Category::TempFile, limit, &mut summary) {
            stop = true;
        }
        if stop {
            break;
        }
    }
    if cancel.load(Ordering::Relaxed)
        && !summary
            .warnings
            .iter()
            .any(|warning| warning.contains("cancelled"))
    {
        summary
            .warnings
            .push("The scan was cancelled; this list is partial.".to_owned());
    }
    if summary.skipped.capped {
        summary.warnings.push(format!(
            "The list stopped at {MAX_CANDIDATES} files to protect memory and time."
        ));
    }
    if summary.candidates.is_empty() {
        summary.warnings.push(format!(
            "Nothing in {} is both older than {} days and recognisably disposable.",
            display_path(&root),
            summary.min_age_days
        ));
    }
    Ok(summary)
}

/// Sends files to the Recycle Bin. Failures are attributed per file, and every success is
/// confirmed by checking that the path is really gone.
pub fn recycle(paths: &[PathBuf], root: &Path, cancel: &AtomicBool) -> Outcome {
    let mut outcome = Outcome::default();
    let guard = match guard_root(root) {
        Ok(guard) => guard,
        Err(reason) => {
            outcome
                .failures
                .extend(paths.iter().map(|path| (path.clone(), reason.clone())));
            return outcome;
        }
    };

    let mut queue: Vec<(PathBuf, u64)> = Vec::new();
    for path in paths {
        if !within(path, &guard) {
            outcome.failures.push((
                path.clone(),
                "the file is no longer inside the reviewed temporary folder".to_owned(),
            ));
            continue;
        }
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.is_file() && !crate::junction::is_reparse_point(&metadata) => {
                queue.push((path.clone(), metadata.len()));
            }
            Ok(_) => outcome.failures.push((
                path.clone(),
                "the item changed since the scan; nothing was removed".to_owned(),
            )),
            Err(_) => outcome
                .failures
                .push((path.clone(), "the file is already gone".to_owned())),
        }
    }

    let mut index = 0;
    while index < queue.len() {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            break;
        }
        let end = (index + BATCH).min(queue.len());
        let batch = &queue[index..end];
        let batch_paths: Vec<PathBuf> = batch.iter().map(|(path, _)| path.clone()).collect();
        if send_to_recycle_bin(&batch_paths).is_ok() {
            confirm_removal(batch, &mut outcome);
        } else {
            // Retry one by one so the user learns which names failed and why.
            for (path, bytes) in batch {
                if cancel.load(Ordering::Relaxed) {
                    outcome.cancelled = true;
                    break;
                }
                match send_to_recycle_bin(std::slice::from_ref(path)) {
                    Ok(()) => {
                        confirm_removal(std::slice::from_ref(&(path.clone(), *bytes)), &mut outcome)
                    }
                    Err(status) => outcome
                        .failures
                        .push((path.clone(), describe(status, path))),
                }
            }
        }
        index = end;
    }
    outcome
}

fn confirm_removal(batch: &[(PathBuf, u64)], outcome: &mut Outcome) {
    for (path, bytes) in batch {
        match fs::symlink_metadata(path) {
            Ok(_) => outcome.failures.push((
                path.clone(),
                "Windows reported success but the file is still present".to_owned(),
            )),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                outcome.recycled.push(path.clone());
                outcome.recycled_bytes = outcome.recycled_bytes.saturating_add(*bytes);
            }
            Err(error) => outcome
                .failures
                .push((path.clone(), format!("Could not verify removal: {error}"))),
        }
    }
}

#[cfg(windows)]
fn send_to_recycle_bin(paths: &[PathBuf]) -> Result<(), i32> {
    use windows_sys::Win32::UI::Shell::{FO_DELETE, SHFILEOPSTRUCTW, SHFileOperationW};

    if paths.is_empty() {
        return Ok(());
    }
    let listing = double_nul_list(paths);
    let mut operation = SHFILEOPSTRUCTW::default();
    operation.hwnd = std::ptr::null_mut();
    operation.wFunc = FO_DELETE;
    operation.pFrom = listing.as_ptr();
    operation.pTo = std::ptr::null();
    operation.fFlags = FLAG_ALLOW_UNDO
        | FLAG_SILENT
        | FLAG_NO_CONFIRMATION
        | FLAG_NO_ERROR_UI
        | FLAG_NO_RECURSE_REPARSE
        | FLAG_NO_RECURSION;
    // SHFileOperationW is a blocking call and runs on a worker thread, never on the UI thread.
    let status = unsafe { SHFileOperationW(std::ptr::addr_of_mut!(operation)) };
    if status == 0 { Ok(()) } else { Err(status) }
}

#[cfg(not(windows))]
fn send_to_recycle_bin(_paths: &[PathBuf]) -> Result<(), i32> {
    Err(-1)
}

/// Builds the `path\0path\0\0` list the shell operation requires.
pub fn double_nul_list(paths: &[PathBuf]) -> Vec<u16> {
    use std::ffi::OsString;
    let mut units: Vec<u16> = Vec::new();
    for path in paths {
        let encoded: Vec<u16> = wide_of(&OsString::from(path));
        units.extend_from_slice(&encoded);
        units.push(0);
    }
    units.push(0);
    units
}

#[cfg(windows)]
fn wide_of(value: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.encode_wide().filter(|unit| *unit != 0).collect()
}

#[cfg(not(windows))]
fn wide_of(value: &std::ffi::OsStr) -> Vec<u16> {
    value
        .to_string_lossy()
        .encode_utf16()
        .filter(|unit| *unit != 0)
        .collect()
}

fn describe(status: i32, path: &Path) -> String {
    let reason = match status {
        0x0000_0002 => "the file was not found".to_owned(),
        0x0000_0005 => "access is denied, possibly because the file is in use".to_owned(),
        0x0000_0020 => "the file is open in another program".to_owned(),
        0x0000_04C7 => "the operation was cancelled".to_owned(),
        0x0000_007A => "the file name is too long for the Recycle Bin".to_owned(),
        other => format!("Windows returned error code {other}"),
    };
    format!("{reason} at {}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration as StdDuration, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock is after unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("diskpilot-cleanup-{tag}-{stamp}"));
        fs::create_dir_all(&path).expect("create isolated cleanup test directory");
        path
    }

    /// Rewrites a file's timestamps so it reads as older than the age limit.
    fn make_old(path: &Path, days: u64) {
        let when = filetime_like(days);
        let file = fs::OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open file");
        file.set_times(fs::FileTimes::new().set_accessed(when).set_modified(when))
            .expect("age the test file");
    }

    fn filetime_like(days: u64) -> SystemTime {
        SystemTime::now()
            .checked_sub(StdDuration::from_secs(days * 86_400 + 3_600))
            .expect("test clock is far from the epoch")
    }

    #[test]
    fn only_disposable_names_are_accepted() {
        assert!(is_disposable_name(Path::new(r"C:\t\report.tmp")));
        assert!(is_disposable_name(Path::new(r"C:\t\setup.TEMP")));
        assert!(is_disposable_name(Path::new(r"C:\t\tmp9A2B")));
        assert!(!is_disposable_name(Path::new(r"C:\t\tmp_report.docx")));
        assert!(!is_disposable_name(Path::new(r"C:\t\tmp_installer.exe")));
        assert!(
            !is_disposable_name(Path::new(r"C:\t\notes.docx")),
            "documents are never cleanup candidates"
        );
        assert!(
            !is_disposable_name(Path::new(r"C:\t\~$letter.docx")),
            "office lock files must stay put"
        );
        assert!(!is_disposable_name(Path::new(r"C:\t\photo.jpg")));
        assert!(!is_disposable_name(Path::new(r"C:\t\archive.zip")));
    }

    #[test]
    fn protected_roots_are_refused_before_any_read() {
        for variable in ["WINDIR", "ProgramFiles", "ProgramData"] {
            let Some(value) = std::env::var_os(variable) else {
                continue;
            };
            let nested = PathBuf::from(value).join("Temp");
            let error = guard_root(&nested)
                .err()
                .unwrap_or_else(|| panic!("{variable} must be refused, got a usable root"));
            if nested.exists() {
                assert!(
                    error.contains("never cleans"),
                    "an existing system path must name the protected location: {error}"
                );
            } else {
                assert!(
                    error.contains("could not be read") || error.contains("never cleans"),
                    "an absent system path must still be refused: {error}"
                );
            }
        }
        #[cfg(windows)]
        {
            let error = guard_root(Path::new(r"C:\")).expect_err("a drive root must be refused");
            assert!(error.contains("drive root"), "got {error}");
        }
    }

    #[test]
    fn the_user_temp_folder_passes_the_guard() {
        let root = temp_dir("guard");
        let resolved = guard_root(&root).expect("an isolated temp folder is allowed");
        assert!(within(&root.join("x.tmp"), &resolved));
        assert!(!within(Path::new(r"C:\Other\file.tmp"), &resolved));
        fs::remove_dir_all(root).expect("remove test directory");
    }

    #[test]
    fn scan_lists_only_old_disposable_files() {
        let root = temp_dir("scan");
        fs::write(root.join("old.tmp"), b"twelve bytes!!").expect("create old temp file");
        fs::write(root.join("fresh.tmp"), b"new").expect("create fresh temp file");
        fs::write(root.join("keep.docx"), b"important").expect("create document");
        fs::create_dir(root.join("workdir")).expect("create sub folder");
        fs::write(root.join("workdir").join("nested.tmp"), b"nested").expect("create nested file");
        make_old(&root.join("old.tmp"), 30);

        let summary = scan(&root, 7, &AtomicBool::new(false)).expect("scan the test folder");
        let paths: Vec<PathBuf> = summary.candidates.iter().map(|c| c.path.clone()).collect();
        assert_eq!(
            paths,
            vec![root.join("old.tmp")],
            "only the aged, disposable, top-level file may be listed"
        );
        assert_eq!(summary.bytes_total, 14);
        assert_eq!(summary.skipped.too_young, 1);
        assert_eq!(summary.skipped.not_matching, 1);
        assert!(
            summary
                .candidates
                .iter()
                .all(|c| c.category == Category::TempFile),
            "nested folders are never listed"
        );
        fs::remove_dir_all(root).expect("remove test directory");
    }

    #[test]
    fn nested_temp_items_are_never_cleanup_candidates() {
        let root = temp_dir("nested");
        let nested = root.join("DiskPilot");
        fs::create_dir_all(&nested).expect("create nested folder");
        fs::write(nested.join("cache.tmp"), b"cached").expect("create nested temp file");
        make_old(&nested.join("cache.tmp"), 30);

        let summary = scan(&root, 7, &AtomicBool::new(false)).expect("scan the test folder");
        assert!(
            summary.candidates.is_empty(),
            "nested user files must stay untouched"
        );
        fs::remove_dir_all(root).expect("remove test directory");
    }

    #[test]
    fn links_and_unreadable_items_are_skipped_not_followed() {
        let root = temp_dir("links");
        let outside = temp_dir("outside");
        fs::write(outside.join("precious.txt"), b"do not touch").expect("create outside file");
        let link = root.join("escape.tmp");
        if crate::junction::create_directory_junction(&link, &outside).is_err() {
            // Symlinks to files need extra privileges, so only the junction case is asserted.
            fs::remove_dir_all(root).expect("remove test root");
            fs::remove_dir_all(outside).expect("remove outside root");
            return;
        }
        let summary = scan(&root, 0, &AtomicBool::new(false)).expect("scan the test folder");
        assert!(
            summary.candidates.is_empty(),
            "a junction is never a candidate"
        );
        assert_eq!(summary.skipped.links, 1);
        assert_eq!(
            fs::read(outside.join("precious.txt")).expect("outside data untouched"),
            b"do not touch"
        );
        fs::remove_dir_all(root).expect("remove test root");
        fs::remove_dir_all(outside).expect("remove outside root");
    }

    #[test]
    fn cancellation_marks_a_partial_list() {
        let root = temp_dir("cancel");
        for index in 0..20 {
            fs::write(root.join(format!("file{index}.tmp")), b"x").expect("create test file");
            make_old(&root.join(format!("file{index}.tmp")), 30);
        }
        let cancel = AtomicBool::new(true);
        let summary = scan(&root, 7, &cancel).expect("scan reports cancellation");
        assert!(
            summary
                .warnings
                .iter()
                .any(|warning| warning.contains("cancelled")),
            "got {:?}",
            summary.warnings
        );
        fs::remove_dir_all(root).expect("remove test directory");
    }

    #[test]
    fn selection_total_uses_verified_sizes_only() {
        let root = temp_dir("select");
        let candidates = vec![
            Candidate {
                path: root.join("a.tmp"),
                bytes: 100,
                modified: None,
                category: Category::TempFile,
            },
            Candidate {
                path: root.join("b.tmp"),
                bytes: 250,
                modified: None,
                category: Category::TempFile,
            },
        ];
        let summary = Summary {
            root: root.clone(),
            at: SystemTime::now(),
            min_age_days: 7,
            candidates,
            bytes_total: 350,
            skipped: Skipped::default(),
            warnings: Vec::new(),
        };
        let selected = vec![root.join("b.tmp"), root.join("missing.tmp")];
        assert_eq!(summary.selected_bytes(&selected), 250);
        assert!(summary.is_selected(&root.join("b.tmp"), &selected));
        assert!(!summary.is_selected(&root.join("a.tmp"), &selected));
    }

    #[test]
    fn the_shell_list_is_double_null_terminated() {
        let paths = vec![
            PathBuf::from("C:\\Temp\\a.tmp"),
            PathBuf::from("C:\\Temp\\b.tmp"),
        ];
        let units = double_nul_list(&paths);
        assert_eq!(units.last(), Some(&0));
        assert_eq!(
            units[units.len() - 2],
            0,
            "the list must end with two nulls"
        );
        let text = String::from_utf16_lossy(&units);
        let parts: Vec<&str> = text.split('\0').collect();
        assert_eq!(parts[0], "C:\\Temp\\a.tmp");
        assert_eq!(parts[1], "C:\\Temp\\b.tmp");
        assert_eq!(parts[2], "");
        assert_eq!(parts[3], "");
    }

    #[test]
    fn recycling_outside_the_reviewed_folder_is_refused() {
        let root = temp_dir("guard-recycle");
        let stranger = temp_dir("stranger");
        fs::write(stranger.join("keep.tmp"), b"keep").expect("create outside file");
        let paths = vec![stranger.join("keep.tmp"), root.join("vanished.tmp")];
        let outcome = recycle(&paths, &root, &AtomicBool::new(false));
        assert!(outcome.recycled.is_empty());
        assert_eq!(outcome.failures.len(), 2);
        assert!(outcome.failures[0].1.contains("no longer inside"));
        assert!(outcome.failures[1].1.contains("already gone"));
        assert_eq!(fs::read(stranger.join("keep.tmp")).unwrap(), b"keep");
        fs::remove_dir_all(root).expect("remove test root");
        fs::remove_dir_all(stranger).expect("remove stranger root");
    }

    #[test]
    fn cancellation_stops_before_the_shell_call() {
        let root = temp_dir("recycle-cancel");
        fs::write(root.join("a.tmp"), b"x").expect("create test file");
        let outcome = recycle(&[root.join("a.tmp")], &root, &AtomicBool::new(true));
        assert!(outcome.cancelled);
        assert!(outcome.recycled.is_empty());
        assert!(
            root.join("a.tmp").exists(),
            "a cancelled run keeps every file"
        );
        fs::remove_dir_all(root).expect("remove test directory");
    }

    /// Read-only smoke check against the real profile Temp folder. Ignored because it
    /// touches the user's own files; it never deletes anything.
    #[test]
    #[ignore = "reads this machine's real temp folder"]
    fn the_real_temp_folder_can_be_listed() {
        let root = temp_root().expect("Windows reports a temp folder");
        let summary = scan(&root, DEFAULT_MIN_AGE_DAYS, &AtomicBool::new(false))
            .expect("the user temp folder passes the guard");
        assert!(
            within(&summary.root, &root) || summary.root.exists(),
            "the listed folder must be the temp folder"
        );
        for candidate in &summary.candidates {
            assert!(
                candidate.path.starts_with(&summary.root),
                "{} escaped the reviewed folder",
                candidate.path.display()
            );
            assert!(
                is_disposable_name(&candidate.path),
                "{} should never be listed",
                candidate.path.display()
            );
            assert!(
                fs::metadata(&candidate.path).is_ok_and(|metadata| metadata.is_file()),
                "listed items must be plain files"
            );
        }
        eprintln!(
            "temp folder {}: {} candidates, {} bytes, skipped {:?}",
            summary.root.display(),
            summary.candidates.len(),
            summary.bytes_total,
            summary.skipped
        );
    }

    /// Deliberately ignored: it sends a real file to this machine's Recycle Bin, which is
    /// recoverable but visible. Run `cargo test -- --ignored` to exercise the shell path.
    #[test]
    #[ignore = "moves a real file into this machine's Recycle Bin"]
    fn the_shell_recycles_a_temp_file_and_reports_the_bytes() {
        let root = temp_dir("live");
        let file = root.join("recycle-me.tmp");
        let payload = b"disposable payload";
        fs::write(&file, payload).expect("create test file");
        let outcome = recycle(&[file.clone()], &root, &AtomicBool::new(false));
        assert!(
            outcome.failures.is_empty(),
            "failures: {:?}",
            outcome.failures
        );
        assert_eq!(outcome.recycled, vec![file.clone()]);
        assert_eq!(outcome.recycled_bytes, payload.len() as u64);
        assert!(!file.exists(), "the file must leave the temp folder");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn error_codes_become_plain_words() {
        let path = Path::new("C:\\Temp\\a.tmp");
        assert!(describe(5, path).contains("access is denied"));
        assert!(describe(32, path).contains("open in another program"));
        assert!(describe(1223, path).contains("cancelled"));
        assert!(describe(4242, path).contains("error code 4242"));
    }
}
