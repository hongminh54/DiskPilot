use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, FileTimes, Metadata, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::{SystemTime, UNIX_EPOCH},
};

const MIN_FREE_RESERVE: u64 = 100 * 1024 * 1024;
const PROGRESS_BATCH: u64 = 16;

#[derive(Clone, Debug)]
pub struct MovePlan {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub bytes: u64,
    pub files: u64,
    pub directories: u64,
    pub destination_free_after: u64,
    /// Replace the vacated source path with an NTFS junction to the destination.
    pub junction: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovePhase {
    Copying,
    Linking,
    RemovingSource,
}

#[derive(Clone, Debug)]
pub enum RelocationEvent {
    PlanningProgress {
        files: u64,
        bytes: u64,
    },
    Planned(Result<MovePlan, String>),
    Progress {
        phase: MovePhase,
        files: u64,
        bytes: u64,
        total_files: u64,
        total_bytes: u64,
    },
    Finished(Result<String, String>),
}

pub fn plan_move(
    source: PathBuf,
    destination_parent: PathBuf,
    junction: bool,
    cancel: &AtomicBool,
    sender: &Sender<RelocationEvent>,
) -> io::Result<MovePlan> {
    let source_meta = fs::symlink_metadata(&source)?;
    reject_reparse(&source, &source_meta)?;
    reject_unsupported_metadata(&source, &source_meta)?;
    reject_alternate_streams(&source)?;
    if !source_meta.is_dir() {
        return Err(invalid("The source must be a folder."));
    }
    let source = fs::canonicalize(source)?;
    let canonical_metadata = fs::symlink_metadata(&source)?;
    reject_reparse(&source, &canonical_metadata)?;
    reject_unsupported_metadata(&source, &canonical_metadata)?;
    reject_alternate_streams(&source)?;
    if !canonical_metadata.is_dir() {
        return Err(invalid(
            "The source changed while the plan was being created.",
        ));
    }
    if source.parent().is_none() {
        return Err(invalid("A drive root cannot be relocated."));
    }
    reject_protected_source(&source)?;
    crate::storage::free_bytes_for_path(&source)?;

    let destination_parent = fs::canonicalize(destination_parent)?;
    if !destination_parent.is_dir() {
        return Err(invalid("The destination must be an existing folder."));
    }
    if destination_parent.starts_with(&source) || source.starts_with(&destination_parent) {
        return Err(invalid(
            "Source and destination must not contain one another. Choose a separate destination folder.",
        ));
    }
    let name = source
        .file_name()
        .ok_or_else(|| invalid("The source folder has no usable name."))?;
    let destination = destination_parent.join(name);
    reject_protected_source(&destination_parent)?;
    ensure_new_destination(&destination)?;
    if crate::storage::same_volume(&source, &destination_parent)? {
        return Err(invalid("Choose a destination on a different drive."));
    }
    if junction {
        validate_junction(&source, &destination)?;
    }

    let mut totals = Totals::default();
    measure_tree(&source, &mut totals, cancel, sender)?;
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Planning cancelled.",
        ));
    }
    let free = crate::storage::free_bytes_for_path(&destination_parent)?;
    if free < totals.bytes.saturating_add(MIN_FREE_RESERVE) {
        return Err(io::Error::new(
            io::ErrorKind::StorageFull,
            format!(
                "The destination needs {} plus a 100 MB reserve, but only {} is available.",
                crate::storage::format_bytes(totals.bytes),
                crate::storage::format_bytes(free)
            ),
        ));
    }

    Ok(MovePlan {
        source,
        destination,
        bytes: totals.bytes,
        files: totals.files,
        directories: totals.directories,
        destination_free_after: free.saturating_sub(totals.bytes),
        junction,
    })
}

/// A junction lives on the source volume and stores an absolute target path, so the
/// source volume must support reparse points and the target drive letter must persist.
fn validate_junction(source: &Path, destination: &Path) -> io::Result<()> {
    let source_volume = crate::storage::volume_info_for_path(source)?;
    if !source_volume.supports_reparse_points() {
        return Err(invalid(&format!(
            "The junction would live on {}, which is formatted as {} and cannot store junctions. Use a plain move instead.",
            source_volume.root, source_volume.file_system
        )));
    }
    let destination_volume = crate::storage::volume_info_for_path(destination)?;
    if !destination_volume.supports_reparse_points() {
        return Err(invalid(&format!(
            "The destination volume {} is formatted as {}, which DiskPilot does not use for junction targets. Use a plain move instead.",
            destination_volume.root, destination_volume.file_system
        )));
    }
    if !destination_volume.is_fixed() {
        return Err(invalid(&format!(
            "A junction keeps pointing at one drive letter, so the destination cannot be on {} ({}). Choose a fixed drive or use a plain move.",
            destination_volume.root,
            crate::storage::drive_type_label(destination_volume.drive_type)
        )));
    }
    crate::junction::validate_target(destination)
}

pub fn execute_move(plan: MovePlan, cancel: Arc<AtomicBool>, sender: Sender<RelocationEvent>) {
    let result = execute(&plan, &cancel, &sender).map_err(|error| {
        format!(
            "{error} Review source and destination at {} before retrying. Copies created by this task are left in place for inspection.",
            plan.destination.display()
        )
    });
    let _ = sender.send(RelocationEvent::Finished(result));
}

#[derive(Default)]
struct Totals {
    files: u64,
    directories: u64,
    bytes: u64,
}

fn measure_tree(
    current: &Path,
    totals: &mut Totals,
    cancel: &AtomicBool,
    sender: &Sender<RelocationEvent>,
) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(());
    }
    let current_metadata = fs::symlink_metadata(current)?;
    reject_reparse(current, &current_metadata)?;
    if !current_metadata.is_dir() {
        return Err(invalid("A source folder changed during planning."));
    }
    for entry in fs::read_dir(current)? {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        reject_reparse(&path, &metadata)?;
        reject_unsupported_metadata(&path, &metadata)?;
        reject_alternate_streams(&path)?;
        if metadata.is_dir() {
            totals.directories = totals.directories.saturating_add(1);
            measure_tree(&path, totals, cancel, sender)?;
        } else if metadata.is_file() {
            totals.files = totals.files.saturating_add(1);
            totals.bytes = totals.bytes.saturating_add(metadata.len());
            if totals.files % PROGRESS_BATCH == 0 {
                let _ = sender.send(RelocationEvent::PlanningProgress {
                    files: totals.files,
                    bytes: totals.bytes,
                });
            }
        } else {
            return Err(invalid(&format!(
                "Unsupported file system item: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

fn execute(
    plan: &MovePlan,
    cancel: &AtomicBool,
    sender: &Sender<RelocationEvent>,
) -> io::Result<String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Relocation cancelled before copying.",
        ));
    }
    ensure_new_destination(&plan.destination)?;
    fs::create_dir(&plan.destination)?;
    let mut copied = Totals::default();
    copy_tree(
        plan,
        &plan.source,
        &plan.destination,
        &mut copied,
        cancel,
        sender,
    )?;
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Relocation cancelled while copying.",
        ));
    }
    if copied.files != plan.files
        || copied.bytes != plan.bytes
        || copied.directories != plan.directories
    {
        return Err(invalid(
            "The source changed after planning. The original was kept.",
        ));
    }

    // Every destination file is created exclusively and hash-checked before this phase begins.
    if plan.junction {
        link_and_clear(plan, cancel, sender)
    } else {
        clear_source(plan, &plan.source, cancel, sender)
    }
}

fn clear_source(
    plan: &MovePlan,
    source_root: &Path,
    cancel: &AtomicBool,
    sender: &Sender<RelocationEvent>,
) -> io::Result<String> {
    let mut removed = Totals::default();
    remove_tree(source_root, source_root, &mut removed, cancel, sender, plan)?;
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Source cleanup was cancelled after the full verified copy was created. The destination contains the data; the source may be partial.",
        ));
    }
    fs::remove_dir(&source_root)?;
    Ok(format!(
        "Moved and verified {} across {} files. Destination: {}",
        crate::storage::format_bytes(plan.bytes),
        plan.files,
        plan.destination.display()
    ))
}

/// The junction is created before any staged original is deleted, so a failed link
/// leaves the folder reachable under its original name.
fn link_and_clear(
    plan: &MovePlan,
    cancel: &AtomicBool,
    sender: &Sender<RelocationEvent>,
) -> io::Result<String> {
    let staging = staging_sibling(&plan.source)?;
    if let Err(error) = fs::rename(&plan.source, &staging) {
        return Err(annotate(
            error,
            &format!(
                " Nothing was deleted: {} stays in place and the verified copy is at {}.",
                plan.source.display(),
                plan.destination.display()
            ),
        ));
    }
    let _ = sender.send(RelocationEvent::Progress {
        phase: MovePhase::Linking,
        files: plan.files,
        bytes: plan.bytes,
        total_files: plan.files,
        total_bytes: plan.bytes,
    });
    if let Err(error) = crate::junction::create_directory_junction(&plan.source, &plan.destination)
    {
        return Err(restore_staging(&plan.source, &staging, error));
    }

    let mut removed = Totals::default();
    let junction_note = format!(
        " The junction at {} already points at the verified copy in {}; unread originals remain in {}.",
        plan.source.display(),
        plan.destination.display(),
        staging.display()
    );
    remove_tree(&staging, &staging, &mut removed, cancel, sender, plan)
        .map_err(|error| annotate(error, &junction_note))?;
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            format!("Source cleanup was cancelled after the junction was created.{junction_note}"),
        ));
    }
    fs::remove_dir(&staging).map_err(|error| {
        annotate(
            error,
            &format!(
                " The move and junction succeeded; only the empty staged folder at {} could not be removed.",
                staging.display()
            ),
        )
    })?;
    Ok(format!(
        "Moved and verified {} across {} files. Junction created: {} → {}",
        crate::storage::format_bytes(plan.bytes),
        plan.files,
        plan.source.display(),
        plan.destination.display()
    ))
}

fn staging_sibling(source: &Path) -> io::Result<PathBuf> {
    let parent = source
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| invalid("The source folder has no parent directory to stage through."))?;
    let name = source
        .file_name()
        .ok_or_else(|| invalid("The source folder has no usable name."))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| invalid("The system clock is before the Unix epoch."))?
        .as_nanos();
    let staging = {
        let mut staging_name = std::ffi::OsString::from(".diskpilot-");
        staging_name.push(name);
        staging_name.push(format!("-{stamp}"));
        parent.join(staging_name)
    };
    if fs::symlink_metadata(&staging).is_ok() {
        return Err(invalid(
            "A staged folder from an earlier attempt already exists. Review it before retrying.",
        ));
    }
    Ok(staging)
}

fn restore_staging(source: &Path, staging: &Path, error: io::Error) -> io::Error {
    match fs::rename(staging, source) {
        Ok(()) => annotate(
            error,
            &format!(
                " The source folder was moved back to {} and nothing was deleted.",
                source.display()
            ),
        ),
        Err(restore) => annotate(
            error,
            &format!(
                " The source folder could not be moved back automatically ({restore}). It is intact in {}; rename it to {} once the junction path is free.",
                staging.display(),
                source.file_name().unwrap_or_default().to_string_lossy()
            ),
        ),
    }
}

fn annotate(error: io::Error, note: &str) -> io::Error {
    io::Error::new(error.kind(), format!("{error}{note}"))
}

fn copy_tree(
    plan: &MovePlan,
    source_dir: &Path,
    destination_dir: &Path,
    copied: &mut Totals,
    cancel: &AtomicBool,
    sender: &Sender<RelocationEvent>,
) -> io::Result<()> {
    let source_metadata = fs::symlink_metadata(source_dir)?;
    reject_reparse(source_dir, &source_metadata)?;
    if !source_metadata.is_dir() {
        return Err(invalid("A source folder changed during copying."));
    }
    let destination_metadata = fs::symlink_metadata(destination_dir)?;
    reject_reparse(destination_dir, &destination_metadata)?;
    if !destination_metadata.is_dir() {
        return Err(invalid("The destination folder changed during copying."));
    }
    for entry in fs::read_dir(source_dir)? {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        let entry = entry?;
        let source = entry.path();
        let relative = source
            .strip_prefix(&plan.source)
            .map_err(|_| invalid("A source path escaped the selected folder."))?;
        let destination = plan.destination.join(relative);
        let metadata = fs::symlink_metadata(&source)?;
        reject_reparse(&source, &metadata)?;
        reject_unsupported_metadata(&source, &metadata)?;
        reject_alternate_streams(&source)?;
        if metadata.is_dir() {
            fs::create_dir(&destination)?;
            copied.directories += 1;
            copy_tree(plan, &source, &destination, copied, cancel, sender)?;
        } else if metadata.is_file() {
            copy_and_verify(&source, &destination, &metadata, cancel)?;
            copied.files += 1;
            copied.bytes = copied.bytes.saturating_add(metadata.len());
            if copied.files % PROGRESS_BATCH == 0 {
                let _ = sender.send(RelocationEvent::Progress {
                    phase: MovePhase::Copying,
                    files: copied.files,
                    bytes: copied.bytes,
                    total_files: plan.files,
                    total_bytes: plan.bytes,
                });
            }
        } else {
            return Err(invalid(&format!(
                "Unsupported file system item: {}",
                source.display()
            )));
        }
    }
    preserve_basic_attributes(destination_dir, &source_metadata)?;
    Ok(())
}

fn copy_and_verify(
    source: &Path,
    destination: &Path,
    before: &Metadata,
    cancel: &AtomicBool,
) -> io::Result<()> {
    let mut input = open_source(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let mut source_hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut copied_bytes = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Relocation cancelled while copying a file.",
            ));
        }
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count])?;
        source_hash.update(&buffer[..count]);
        copied_bytes = copied_bytes.saturating_add(count as u64);
    }
    output.flush()?;
    output.sync_all()?;
    drop(output);
    let after = input.metadata()?;
    if copied_bytes != before.len()
        || after.len() != before.len()
        || after.modified().ok() != before.modified().ok()
    {
        return Err(invalid(&format!(
            "Source file changed while copying: {}",
            source.display()
        )));
    }
    let destination_hash = hash_file_cancellable(destination, Some(cancel))?;
    if source_hash.finalize().as_slice() != destination_hash {
        return Err(invalid(&format!(
            "Destination verification failed: {}",
            destination.display()
        )));
    }
    if let Ok(modified) = before.modified() {
        OpenOptions::new()
            .write(true)
            .open(destination)?
            .set_times(FileTimes::new().set_modified(modified))?;
    }
    preserve_basic_attributes(destination, before)?;
    Ok(())
}

fn hash_file_cancellable(path: &Path, cancel: Option<&AtomicBool>) -> io::Result<Vec<u8>> {
    let mut file = open_source(path)?;
    hash_reader(&mut file, cancel)
}

fn hash_reader(file: &mut File, cancel: Option<&AtomicBool>) -> io::Result<Vec<u8>> {
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Relocation cancelled during verification.",
            ));
        }
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(hash.finalize().to_vec())
}

fn remove_tree(
    root: &Path,
    path: &Path,
    removed: &mut Totals,
    cancel: &AtomicBool,
    sender: &Sender<RelocationEvent>,
    plan: &MovePlan,
) -> io::Result<()> {
    let directory_metadata = fs::symlink_metadata(path)?;
    reject_reparse(path, &directory_metadata)?;
    reject_unsupported_metadata(path, &directory_metadata)?;
    reject_alternate_streams(path)?;
    if !directory_metadata.is_dir() {
        return Err(invalid("A source folder changed before cleanup."));
    }
    for entry in fs::read_dir(path)? {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        let entry = entry?;
        let child = entry.path();
        let metadata = fs::symlink_metadata(&child)?;
        reject_reparse(&child, &metadata)?;
        reject_unsupported_metadata(&child, &metadata)?;
        reject_alternate_streams(&child)?;
        if metadata.is_dir() {
            remove_tree(root, &child, removed, cancel, sender, plan)?;
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            fs::remove_dir(&child)?;
            removed.directories += 1;
        } else if metadata.is_file() {
            let size = metadata.len();
            let relative = child
                .strip_prefix(root)
                .map_err(|_| invalid("A source path escaped the selected folder."))?;
            let destination = plan.destination.join(relative);
            let mut source_file = open_stable_source(&child)?;
            let mut destination_file = open_stable_destination(&destination)?;
            if metadata.len() != destination_file.metadata()?.len()
                || hash_reader(&mut source_file, Some(cancel))?
                    != hash_reader(&mut destination_file, Some(cancel))?
            {
                return Err(invalid(&format!(
                    "Verification changed before source cleanup; kept source file: {}",
                    child.display()
                )));
            }
            fs::remove_file(&child)?;
            removed.files += 1;
            removed.bytes = removed.bytes.saturating_add(size);
            if removed.files % PROGRESS_BATCH == 0 {
                let _ = sender.send(RelocationEvent::Progress {
                    phase: MovePhase::RemovingSource,
                    files: removed.files,
                    bytes: removed.bytes,
                    total_files: plan.files,
                    total_bytes: plan.bytes,
                });
            }
        } else {
            return Err(invalid(
                "Source contains an unsupported item; cleanup stopped.",
            ));
        }
    }
    Ok(())
}

fn reject_protected_source(source: &Path) -> io::Result<()> {
    if source.parent().is_none() || source.file_name().is_none() {
        return Err(invalid("A volume root cannot be relocated."));
    }
    for variable in [
        "WINDIR",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "APPDATA",
        "LOCALAPPDATA",
    ] {
        if let Some(value) = std::env::var_os(variable) {
            let protected = PathBuf::from(value);
            if protected.exists() {
                let protected = fs::canonicalize(protected)?;
                if path_is_within(source, &protected) {
                    return Err(invalid(
                        "Windows, application, and app-data folders cannot be relocated automatically.",
                    ));
                }
            }
        }
    }
    Ok(())
}

fn path_is_within(path: &Path, parent: &Path) -> bool {
    let path = path.to_string_lossy().to_lowercase();
    let mut parent = parent.to_string_lossy().to_lowercase();
    if !parent.ends_with('\\') && !parent.ends_with('/') {
        parent.push(std::path::MAIN_SEPARATOR);
    }
    path == parent.trim_end_matches(['\\', '/']) || path.starts_with(&parent)
}

fn reject_reparse(path: &Path, metadata: &Metadata) -> io::Result<()> {
    if metadata.file_type().is_symlink() || crate::junction::is_reparse_point(metadata) {
        return Err(invalid(&format!(
            "Links and junctions are not supported: {}",
            path.display()
        )));
    }
    Ok(())
}

fn reject_unsupported_metadata(path: &Path, metadata: &Metadata) -> io::Result<()> {
    if metadata.is_file() && metadata.permissions().readonly() {
        return Err(invalid(&format!(
            "Read-only files cannot be moved safely without changing permissions: {}",
            path.display()
        )));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        let attributes = metadata.file_attributes();
        let unsupported = 0x200 | 0x4000 | 0x1000 | 0x40 | 0x100;
        if attributes & unsupported != 0 {
            return Err(invalid(&format!(
                "Compressed, sparse, encrypted, offline, or temporary items are not supported: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn reject_alternate_streams(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{GetLastError, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{
            FindClose, FindFirstStreamW, FindNextStreamW, WIN32_FIND_STREAM_DATA,
        },
    };

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut data = WIN32_FIND_STREAM_DATA::default();
    let handle = unsafe {
        FindFirstStreamW(
            wide.as_ptr(),
            0,
            (&mut data as *mut WIN32_FIND_STREAM_DATA).cast::<std::ffi::c_void>(),
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        let error = unsafe { GetLastError() };
        // Error 87 means this filesystem does not support named streams.
        if error == 87 || error == 38 {
            return Ok(());
        }
        return Err(io::Error::last_os_error());
    }
    let result = (|| {
        loop {
            let end = data
                .cStreamName
                .iter()
                .position(|ch| *ch == 0)
                .unwrap_or(data.cStreamName.len());
            let stream = String::from_utf16_lossy(&data.cStreamName[..end]);
            if stream != "::$DATA" {
                return Err(invalid(&format!(
                    "Named data streams are not supported for relocation: {}",
                    path.display()
                )));
            }
            if unsafe {
                FindNextStreamW(
                    handle,
                    (&mut data as *mut WIN32_FIND_STREAM_DATA).cast::<std::ffi::c_void>(),
                )
            } == 0
            {
                let error = unsafe { GetLastError() };
                if error == 38 {
                    break;
                }
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    })();
    unsafe { FindClose(handle) };
    result
}

#[cfg(not(windows))]
fn reject_alternate_streams(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(windows)]
fn preserve_basic_attributes(destination: &Path, source: &Metadata) -> io::Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt};
    use windows_sys::Win32::Storage::FileSystem::SetFileAttributesW;

    let attributes = source.file_attributes() & (0x2 | 0x4 | 0x20);
    let attributes = if attributes == 0 { 0x80 } else { attributes };
    let wide: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    if unsafe { SetFileAttributesW(wide.as_ptr(), attributes) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(windows))]
fn preserve_basic_attributes(_destination: &Path, _source: &Metadata) -> io::Result<()> {
    Ok(())
}

#[cfg(windows)]
fn open_source(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(0x0020_0000) // FILE_FLAG_OPEN_REPARSE_POINT
        .open(path)?;
    if crate::junction::is_reparse_point(&file.metadata()?) {
        return Err(invalid(&format!(
            "Links and junctions are not supported: {}",
            path.display()
        )));
    }
    Ok(file)
}

#[cfg(not(windows))]
fn open_source(path: &Path) -> io::Result<File> {
    File::open(path)
}

#[cfg(windows)]
fn open_stable_source(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    let file = OpenOptions::new()
        .read(true)
        .share_mode(0x1 | 0x4) // FILE_SHARE_READ | FILE_SHARE_DELETE; deny concurrent writes
        .custom_flags(0x0020_0000) // FILE_FLAG_OPEN_REPARSE_POINT
        .open(path)?;
    if crate::junction::is_reparse_point(&file.metadata()?) {
        return Err(invalid(
            "Links and junctions are not supported during source cleanup.",
        ));
    }
    Ok(file)
}

#[cfg(not(windows))]
fn open_stable_source(path: &Path) -> io::Result<File> {
    File::open(path)
}

#[cfg(windows)]
fn open_stable_destination(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    let file = OpenOptions::new()
        .read(true)
        .share_mode(0x1) // Hold a read-only handle while the matching source is removed.
        .custom_flags(0x0020_0000) // FILE_FLAG_OPEN_REPARSE_POINT
        .open(path)?;
    if crate::junction::is_reparse_point(&file.metadata()?) {
        return Err(invalid(
            "The destination changed to a link during verification.",
        ));
    }
    Ok(file)
}

#[cfg(not(windows))]
fn open_stable_destination(path: &Path) -> io::Result<File> {
    File::open(path)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn ensure_new_destination(destination: &Path) -> io::Result<()> {
    match fs::symlink_metadata(destination) {
        Ok(_) => Err(invalid(
            "The destination folder already exists; DiskPilot will not overwrite it.",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("diskpilot-relocation-{stamp}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn copies_and_verifies_files_without_overwriting() {
        let root = temp_dir();
        let source = root.join("source");
        let parent = root.join("target-parent");
        fs::create_dir(&source).unwrap();
        fs::create_dir(&parent).unwrap();
        fs::create_dir(source.join("nested")).unwrap();
        fs::write(source.join("nested").join("sample.bin"), b"test payload").unwrap();
        let cancel = AtomicBool::new(false);
        let (sender, _receiver) = std::sync::mpsc::channel();
        let mut totals = Totals::default();
        measure_tree(&source, &mut totals, &cancel, &sender).unwrap();
        assert_eq!(totals.files, 1);
        assert_eq!(totals.bytes, 12);

        let plan = MovePlan {
            source: source.clone(),
            destination: parent.join("source"),
            bytes: totals.bytes,
            files: totals.files,
            directories: totals.directories,
            destination_free_after: 0,
            junction: false,
        };
        let (sender, _receiver) = std::sync::mpsc::channel();
        execute_move(plan.clone(), Arc::new(AtomicBool::new(false)), sender);
        assert!(!source.exists());
        assert_eq!(
            fs::read(plan.destination.join("nested").join("sample.bin")).unwrap(),
            b"test payload"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn destination_check_refuses_an_existing_path() {
        let root = temp_dir();
        let source = root.join("source");
        let parent = root.join("target-parent");
        fs::create_dir(&source).unwrap();
        fs::create_dir(&parent).unwrap();
        fs::create_dir(parent.join("source")).unwrap();
        let result = ensure_new_destination(&parent.join("source"));
        assert!(result.unwrap_err().to_string().contains("already exists"));
        assert!(source.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_before_copy_keeps_the_source() {
        let root = temp_dir();
        let source = root.join("source");
        let destination = root.join("destination");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("important.txt"), b"keep me").unwrap();
        let plan = MovePlan {
            source: source.clone(),
            destination: destination.clone(),
            bytes: 7,
            files: 1,
            directories: 0,
            destination_free_after: 0,
            junction: false,
        };
        let result = execute(&plan, &AtomicBool::new(true), &std::sync::mpsc::channel().0);
        assert!(result.is_err());
        assert_eq!(fs::read(source.join("important.txt")).unwrap(), b"keep me");
        assert!(!destination.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn junction_mode_leaves_a_working_link_and_no_staging_folder() {
        let root = temp_dir();
        let source = root.join("source");
        let parent = root.join("target-parent");
        fs::create_dir(&source).unwrap();
        fs::create_dir(&parent).unwrap();
        fs::create_dir(source.join("nested")).unwrap();
        fs::write(source.join("nested").join("sample.bin"), b"linked payload").unwrap();
        let plan = MovePlan {
            source: source.clone(),
            destination: parent.join("source"),
            bytes: 14,
            files: 1,
            directories: 1,
            destination_free_after: 0,
            junction: true,
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        execute_move(plan.clone(), Arc::new(AtomicBool::new(false)), sender);
        let finished = receiver
            .iter()
            .find_map(|event| match event {
                RelocationEvent::Finished(result) => Some(result),
                _ => None,
            })
            .expect("finish event");
        assert!(finished.is_ok(), "junction move failed: {finished:?}");
        assert!(finished.unwrap().contains("Junction created"));

        let link = crate::junction::classify(&source).expect("classify the created link");
        let crate::junction::LinkKind::Junction { target } = link else {
            panic!("the original path should hold a junction, got {link:?}");
        };
        assert_eq!(
            target.to_string_lossy().to_lowercase(),
            plan.destination.to_string_lossy().to_lowercase()
        );
        assert_eq!(
            fs::read(source.join("nested").join("sample.bin")).expect("read through the junction"),
            b"linked payload"
        );
        assert_eq!(
            fs::read(plan.destination.join("nested").join("sample.bin")).unwrap(),
            b"linked payload"
        );
        let staged: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(".diskpilot-"))
            .collect();
        assert!(staged.is_empty(), "staged folder left behind: {staged:?}");

        let removal = crate::junction::remove_directory_junction(&source).expect("remove junction");
        assert!(removal.target_present);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn a_failed_junction_restores_the_original_path() {
        let root = temp_dir();
        let source = root.join("source");
        let staging = root.join(".diskpilot-source-1");
        fs::create_dir(&staging).unwrap();
        fs::write(staging.join("keep.txt"), b"keep me").unwrap();

        let reported = restore_staging(
            &source,
            &staging,
            io::Error::other("simulated junction failure"),
        );
        let message = reported.to_string();
        assert!(message.contains("simulated junction failure"));
        assert!(message.contains("moved back to"));
        assert!(!staging.exists());
        assert_eq!(fs::read(source.join("keep.txt")).unwrap(), b"keep me");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn staging_path_stays_beside_the_source() {
        let root = temp_dir();
        let source = root.join("My Folder");
        fs::create_dir(&source).unwrap();
        let staging = staging_sibling(&source).expect("build a staging path");
        assert_eq!(staging.parent().unwrap(), source.parent().unwrap());
        let name = staging.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with(".diskpilot-My Folder-"), "got {name}");
        assert!(!staging.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
