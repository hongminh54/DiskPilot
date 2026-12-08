use std::{
    collections::{HashMap, VecDeque},
    fs, io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
    time::SystemTime,
};

const MAX_LARGEST_FILES: usize = 100;
const MAX_FOLDER_BUCKETS: usize = 4096;
const MAX_FILE_TYPE_BUCKETS: usize = 128;
const OTHER_FOLDERS: &str = "(other folders)";
const OTHER_FILE_TYPES: &str = "(other types)";
const REPORT_EVERY_ENTRIES: u64 = 256;

#[derive(Clone, Debug)]
pub struct LargeFile {
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

#[derive(Clone, Debug)]
pub struct FolderSize {
    pub name: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ScanProgress {
    pub visited_entries: u64,
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
    pub inaccessible: u64,
    pub skipped_links: u64,
}

#[derive(Clone, Debug)]
pub struct ScanReport {
    pub root: PathBuf,
    pub progress: ScanProgress,
    pub largest_files: Vec<LargeFile>,
    pub folders: Vec<FolderSize>,
    pub file_types: Vec<(String, u64)>,
    pub cancelled: bool,
}

#[derive(Clone, Debug)]
pub enum ScanEvent {
    Progress(ScanProgress),
    Finished(Result<ScanReport, String>),
}

pub fn scan_folder(root: PathBuf, cancel: Arc<AtomicBool>, sender: SyncSender<ScanEvent>) {
    let result = scan(root, &cancel, &sender).map_err(|error| error.to_string());
    let _ = sender.send(ScanEvent::Finished(result));
}

fn scan(
    root: PathBuf,
    cancel: &AtomicBool,
    sender: &SyncSender<ScanEvent>,
) -> io::Result<ScanReport> {
    let root_meta = fs::symlink_metadata(&root)?;
    if root_meta.file_type().is_symlink() || crate::junction::is_reparse_point(&root_meta) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Scanning a symbolic link or junction as the root is not supported",
        ));
    }
    if !root_meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose a folder to scan",
        ));
    }

    let mut pending = VecDeque::from([root.clone()]);
    let mut progress = ScanProgress::default();
    let mut largest_files: Vec<LargeFile> = Vec::new();
    let mut folder_sizes: HashMap<String, u64> = HashMap::new();
    let mut file_types: HashMap<String, u64> = HashMap::new();
    let mut cancelled = false;

    while let Some(directory) = pending.pop_back() {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let read_dir = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) => {
                tracing::debug!(path = %directory.display(), %error, "Skipping inaccessible folder");
                progress.inaccessible += 1;
                continue;
            }
        };

        for entry in read_dir {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    tracing::debug!(%error, "Skipping unreadable directory entry");
                    progress.inaccessible += 1;
                    continue;
                }
            };
            progress.visited_entries += 1;
            let path = entry.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) => {
                    tracing::debug!(path = %path.display(), %error, "Skipping inaccessible item");
                    progress.inaccessible += 1;
                    report_progress(&progress, sender);
                    continue;
                }
            };
            let kind = metadata.file_type();
            if kind.is_symlink() || crate::junction::is_reparse_point(&metadata) {
                progress.skipped_links += 1;
            } else if kind.is_dir() {
                progress.directories += 1;
                if directory == root {
                    add_bounded_bucket(
                        &mut folder_sizes,
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        0,
                        MAX_FOLDER_BUCKETS,
                        OTHER_FOLDERS,
                    );
                }
                pending.push_back(path);
            } else if kind.is_file() {
                progress.files += 1;
                let size = metadata.len();
                progress.bytes = progress.bytes.saturating_add(size);
                if let Ok(relative) = path.strip_prefix(&root) {
                    if relative.components().count() > 1 {
                        if let Some(first) = relative.components().next() {
                            let name = first.as_os_str().to_string_lossy().into_owned();
                            add_bounded_bucket(
                                &mut folder_sizes,
                                name,
                                size,
                                MAX_FOLDER_BUCKETS,
                                OTHER_FOLDERS,
                            );
                        }
                    }
                }
                let extension = path
                    .extension()
                    .and_then(|part| part.to_str())
                    .map(|part| format!(".{}", part.to_ascii_lowercase()))
                    .unwrap_or_else(|| "(no extension)".to_owned());
                add_bounded_bucket(
                    &mut file_types,
                    extension,
                    size,
                    MAX_FILE_TYPE_BUCKETS,
                    OTHER_FILE_TYPES,
                );
                largest_files.push(LargeFile {
                    path,
                    size,
                    modified: metadata.modified().ok(),
                });
                if largest_files.len() > MAX_LARGEST_FILES * 2 {
                    largest_files.sort_by(|a, b| b.size.cmp(&a.size));
                    largest_files.truncate(MAX_LARGEST_FILES);
                }
            }
            report_progress(&progress, sender);
        }
        if cancelled {
            break;
        }
    }

    largest_files.sort_by(|a, b| b.size.cmp(&a.size));
    largest_files.truncate(MAX_LARGEST_FILES);
    let mut folders: Vec<_> = folder_sizes
        .into_iter()
        .map(|(name, size)| FolderSize { name, size })
        .collect();
    folders.sort_by(|a, b| b.size.cmp(&a.size));
    folders.truncate(MAX_LARGEST_FILES);
    let mut file_types: Vec<_> = file_types.into_iter().collect();
    file_types.sort_by(|a, b| b.1.cmp(&a.1));
    report_progress(&progress, sender);
    Ok(ScanReport {
        root,
        progress,
        largest_files,
        folders,
        file_types,
        cancelled,
    })
}

/// Keeps analyzer aggregation memory bounded even for adversarially large folder trees or
/// files with thousands of distinct extensions. Overflow entries retain the byte totals.
fn add_bounded_bucket(
    buckets: &mut HashMap<String, u64>,
    name: String,
    bytes: u64,
    limit: usize,
    overflow: &str,
) {
    if buckets.contains_key(&name) {
        let total = buckets.get_mut(&name).expect("bucket checked above");
        *total = total.saturating_add(bytes);
    } else if buckets.len() < limit.saturating_sub(1) {
        buckets.insert(name, bytes);
    } else {
        let total = buckets.entry(overflow.to_owned()).or_default();
        *total = total.saturating_add(bytes);
    }
}

#[cfg(test)]
mod aggregation_tests {
    use super::add_bounded_bucket;
    use std::collections::HashMap;

    #[test]
    fn aggregation_caps_unique_names_and_preserves_overflow_bytes() {
        let mut buckets = HashMap::new();
        add_bounded_bucket(&mut buckets, "first".to_owned(), 2, 3, "(other)");
        add_bounded_bucket(&mut buckets, "second".to_owned(), 3, 3, "(other)");
        add_bounded_bucket(&mut buckets, "third".to_owned(), 5, 3, "(other)");
        add_bounded_bucket(&mut buckets, "third".to_owned(), 7, 3, "(other)");

        assert_eq!(buckets.len(), 3);
        assert_eq!(buckets.get("first"), Some(&2));
        assert_eq!(buckets.get("second"), Some(&3));
        assert_eq!(buckets.get("(other)"), Some(&12));
    }
}

fn report_progress(progress: &ScanProgress, sender: &SyncSender<ScanEvent>) {
    if progress.visited_entries > 0 && progress.visited_entries % REPORT_EVERY_ENTRIES == 0 {
        let _ = sender.try_send(ScanEvent::Progress(progress.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::{ScanEvent, scan_folder};
    use std::{
        fs,
        sync::{Arc, atomic::AtomicBool, mpsc},
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_dir() -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock is after unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("diskpilot-scan-{stamp}"));
        fs::create_dir_all(&path).expect("create isolated scan test directory");
        path
    }

    #[test]
    fn scan_summarizes_files_and_nested_folders() {
        let root = temp_dir();
        fs::create_dir(root.join("nested")).expect("create nested folder");
        fs::write(root.join("one.txt"), b"12345").expect("create test file");
        fs::write(root.join("nested").join("two.bin"), b"1234567")
            .expect("create nested test file");
        let (sender, receiver) = mpsc::sync_channel(1);
        scan_folder(root.clone(), Arc::new(AtomicBool::new(false)), sender);
        let report = receiver
            .iter()
            .find_map(|event| match event {
                ScanEvent::Finished(Ok(report)) => Some(report),
                _ => None,
            })
            .expect("scan report");
        assert_eq!(report.progress.files, 2);
        assert_eq!(report.progress.bytes, 12);
        assert_eq!(report.folders[0].name, "nested");
        assert_eq!(report.folders[0].size, 7);
        assert!(
            report
                .file_types
                .iter()
                .any(|(kind, size)| kind == ".txt" && *size == 5)
        );
        fs::remove_dir_all(root).expect("remove isolated scan directory");
    }

    #[test]
    fn scan_rejects_missing_root() {
        let missing = temp_dir();
        fs::remove_dir_all(&missing).expect("remove test directory");
        let (sender, receiver) = mpsc::sync_channel(1);
        scan_folder(missing, Arc::new(AtomicBool::new(false)), sender);
        assert!(
            receiver
                .iter()
                .any(|event| matches!(event, ScanEvent::Finished(Err(_))))
        );
    }

    #[test]
    #[cfg(windows)]
    fn scan_skips_junctions_instead_of_following_them() {
        let root = temp_dir();
        let data = root.join("data");
        fs::create_dir(&data).expect("create data folder");
        fs::write(data.join("one.txt"), b"12345").expect("create test file");
        crate::junction::create_directory_junction(&root.join("mirror"), &data)
            .expect("create junction");

        let (sender, receiver) = mpsc::sync_channel(1);
        scan_folder(root.clone(), Arc::new(AtomicBool::new(false)), sender);
        let report = receiver
            .iter()
            .find_map(|event| match event {
                ScanEvent::Finished(Ok(report)) => Some(report),
                _ => None,
            })
            .expect("scan report");
        assert_eq!(report.progress.files, 1, "junction data counted twice");
        assert_eq!(report.progress.bytes, 5);
        assert_eq!(report.progress.skipped_links, 1);

        let removal =
            crate::junction::remove_directory_junction(&root.join("mirror")).expect("remove link");
        assert!(removal.target_present);
        fs::remove_dir_all(root).expect("remove test directories");
    }

    #[test]
    #[cfg(windows)]
    fn scan_refuses_a_junction_as_the_root() {
        let root = temp_dir();
        let data = root.join("data");
        fs::create_dir(&data).expect("create data folder");
        let link = root.join("mirror");
        crate::junction::create_directory_junction(&link, &data).expect("create junction");

        let (sender, receiver) = mpsc::sync_channel(1);
        scan_folder(link.clone(), Arc::new(AtomicBool::new(false)), sender);
        assert!(receiver.iter().any(|event| matches!(
            event,
            ScanEvent::Finished(Err(message)) if message.contains("junction")
        )));

        crate::junction::remove_directory_junction(&link).expect("remove link");
        fs::remove_dir_all(root).expect("remove test directories");
    }
}
