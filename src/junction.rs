//! NTFS directory junction support: create, classify, and remove mount-point links.
//!
//! A junction is a reparse point that stores an absolute target path. Removing the
//! junction leaves the target data untouched, so removal is only offered for paths
//! whose reparse tag was read back from the file system.

use std::{fs, io, path::Path, path::PathBuf};

#[cfg(windows)]
const REPARSE_ATTRIBUTE: u32 = 0x400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkKind {
    Plain,
    Junction { target: PathBuf },
    OtherReparse { tag: u32 },
}

#[derive(Clone, Debug)]
pub struct Removal {
    pub link: PathBuf,
    pub target: PathBuf,
    pub target_present: bool,
}

#[cfg(windows)]
pub fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & REPARSE_ATTRIBUTE != 0
}

#[cfg(not(windows))]
pub fn is_reparse_point(_metadata: &fs::Metadata) -> bool {
    false
}

#[cfg(windows)]
pub fn create_directory_junction(link: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT},
        System::{IO::DeviceIoControl, Ioctl::FSCTL_SET_REPARSE_POINT},
    };

    let target_metadata = fs::symlink_metadata(target)?;
    if !target_metadata.is_dir() || is_reparse_point(&target_metadata) {
        return Err(invalid(
            "A junction target must be an existing folder that is not itself a link.",
        ));
    }
    match fs::symlink_metadata(link) {
        Ok(_) => {
            return Err(invalid(
                "The junction path already exists, so no link was created.",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let print_name = drive_path(target)?;
    let buffer = mount_point_buffer(&format!("\\??\\{print_name}"), &print_name)?;

    fs::create_dir(link)?;
    let status = (|| -> io::Result<()> {
        let handle = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0x1 | 0x2 | 0x4)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(link)?;
        let mut returned = 0u32;
        let result = unsafe {
            DeviceIoControl(
                handle.as_raw_handle() as HANDLE,
                FSCTL_SET_REPARSE_POINT,
                buffer.as_ptr().cast(),
                buffer.len() as u32,
                std::ptr::null_mut(),
                0,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        drop(handle);
        if result == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    })();
    if let Err(error) = status {
        // The folder created moments ago is still empty, so removing it cannot lose data.
        let _ = fs::remove_dir(link);
        return Err(error);
    }
    Ok(())
}

#[cfg(windows)]
pub fn classify(path: &Path) -> io::Result<LinkKind> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(LinkKind::Plain),
        Err(error) => return Err(error),
    };
    if !is_reparse_point(&metadata) {
        return Ok(LinkKind::Plain);
    }
    let buffer = reparse_data(path)?;
    if buffer.len() < 16 {
        return Err(invalid("The reparse data for this item is not readable."));
    }
    let tag = read_u32(&buffer, 0);
    if tag != mount_point_tag() {
        return Ok(LinkKind::OtherReparse { tag });
    }
    let payload = &buffer[16..];
    let print = read_path(
        payload,
        read_u16(&buffer, 12) as usize,
        read_u16(&buffer, 14) as usize,
    );
    let substitute = read_path(
        payload,
        read_u16(&buffer, 8) as usize,
        read_u16(&buffer, 10) as usize,
    )
    .map(|name| strip_device_prefix(&name));
    let target = print
        .or(substitute)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| invalid("The junction does not report a usable target path."))?;
    Ok(LinkKind::Junction {
        target: PathBuf::from(target),
    })
}

#[cfg(windows)]
pub fn remove_directory_junction(path: &Path) -> io::Result<Removal> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::RemoveDirectoryW;

    let target = match classify(path)? {
        LinkKind::Junction { target } => target,
        LinkKind::Plain => {
            return Err(invalid(&format!(
                "{} is a normal folder, not a junction. DiskPilot will not delete it.",
                path.display()
            )));
        }
        LinkKind::OtherReparse { tag } => {
            return Err(invalid(&format!(
                "Only NTFS junctions can be removed here; this item uses reparse tag 0x{tag:X}."
            )));
        }
    };
    // Only the reparse point itself is passed to RemoveDirectoryW, never its target,
    // so the data on the destination volume stays in place.
    let wide: Vec<u16> = trim_separators(path)
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    if unsafe { RemoveDirectoryW(wide.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Removal {
        link: path.to_path_buf(),
        target_present: fs::symlink_metadata(&target).is_ok(),
        target,
    })
}

/// Confirms a target can be represented in a mount-point reparse buffer without
/// touching the file system, so planning can fail before any data moves.
#[cfg(windows)]
pub fn validate_target(target: &Path) -> io::Result<()> {
    let print_name = drive_path(target)?;
    mount_point_buffer(&format!("\\??\\{print_name}"), &print_name).map(|_| ())
}

#[cfg(not(windows))]
pub fn validate_target(_target: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Directory junctions are implemented for Windows only",
    ))
}

#[cfg(windows)]
fn mount_point_buffer(substitute: &str, print: &str) -> io::Result<Vec<u8>> {
    use windows_sys::Win32::Storage::FileSystem::MAXIMUM_REPARSE_DATA_BUFFER_SIZE;

    let substitute_units: Vec<u16> = substitute.encode_utf16().collect();
    let print_units: Vec<u16> = print.encode_utf16().collect();
    let substitute_bytes = (substitute_units.len() + 1) * 2;
    let print_bytes = (print_units.len() + 1) * 2;
    let data_length = 8 + substitute_bytes + print_bytes;
    let total = 8 + data_length;
    if total > MAXIMUM_REPARSE_DATA_BUFFER_SIZE as usize
        || data_length > u16::MAX as usize
        || substitute_bytes > u16::MAX as usize
        || print_bytes > u16::MAX as usize
    {
        return Err(invalid(
            "The junction target path is too long to store in a reparse point.",
        ));
    }
    let mut buffer = vec![0u8; total];
    write_u32(&mut buffer, 0, mount_point_tag());
    write_u16(&mut buffer, 4, data_length as u16);
    write_u16(&mut buffer, 8, 0);
    write_u16(&mut buffer, 10, (substitute_units.len() * 2) as u16);
    write_u16(&mut buffer, 12, substitute_bytes as u16);
    write_u16(&mut buffer, 14, (print_units.len() * 2) as u16);
    write_units(&mut buffer, 16, &substitute_units);
    write_units(&mut buffer, 16 + substitute_bytes, &print_units);
    Ok(buffer)
}

#[cfg(windows)]
fn reparse_data(path: &Path) -> io::Result<Vec<u8>> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::{os::windows::io::AsRawHandle, ptr};
    use windows_sys::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
            MAXIMUM_REPARSE_DATA_BUFFER_SIZE,
        },
        System::{IO::DeviceIoControl, Ioctl::FSCTL_GET_REPARSE_POINT},
    };

    let mut buffer = vec![0u8; MAXIMUM_REPARSE_DATA_BUFFER_SIZE as usize];
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(0x1 | 0x2 | 0x4)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let mut returned = 0u32;
    let result = unsafe {
        DeviceIoControl(
            handle.as_raw_handle() as HANDLE,
            FSCTL_GET_REPARSE_POINT,
            ptr::null(),
            0,
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
            &mut returned,
            ptr::null_mut(),
        )
    };
    drop(handle);
    if result == 0 {
        return Err(io::Error::last_os_error());
    }
    buffer.truncate(returned as usize);
    Ok(buffer)
}

#[cfg(windows)]
fn mount_point_tag() -> u32 {
    windows_sys::Win32::System::SystemServices::IO_REPARSE_TAG_MOUNT_POINT
}

#[cfg(windows)]
fn write_u16(buffer: &mut [u8], offset: usize, value: u16) {
    buffer[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

#[cfg(windows)]
fn write_u32(buffer: &mut [u8], offset: usize, value: u32) {
    buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

#[cfg(windows)]
fn write_units(buffer: &mut [u8], offset: usize, units: &[u16]) {
    for (index, unit) in units.iter().enumerate() {
        write_u16(buffer, offset + index * 2, *unit);
    }
}

#[cfg(windows)]
fn read_u16(buffer: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([buffer[offset], buffer[offset + 1]])
}

#[cfg(windows)]
fn read_u32(buffer: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        buffer[offset],
        buffer[offset + 1],
        buffer[offset + 2],
        buffer[offset + 3],
    ])
}

/// Bounds-checked UTF-16 read, so a malformed reparse buffer cannot panic the app.
#[cfg(windows)]
fn read_path(payload: &[u8], offset: usize, length: usize) -> Option<String> {
    let end = offset.checked_add(length)?;
    if length % 2 != 0 || end > payload.len() {
        return None;
    }
    let units: Vec<u16> = payload[offset..end]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    Some(
        String::from_utf16_lossy(&units)
            .trim_end_matches('\0')
            .to_owned(),
    )
}

#[cfg(windows)]
fn strip_device_prefix(name: &str) -> String {
    name.strip_prefix("\\??\\")
        .or_else(|| name.strip_prefix("\\\\.\\"))
        .unwrap_or(name)
        .to_owned()
}

/// Converts a possibly verbatim (`\\?\C:\...`) path into the `C:\...` form junctions store.
#[cfg(windows)]
fn drive_path(path: &Path) -> io::Result<String> {
    let text = strip_device_prefix(&path.to_string_lossy());
    let bytes = text.as_bytes();
    if bytes.len() < 2 || bytes[1] != b':' || !bytes[0].is_ascii_alphabetic() {
        return Err(invalid(&format!(
            "A junction target must be an absolute drive path, but {} is not.",
            path.display()
        )));
    }
    Ok(trim_separators(Path::new(&text))
        .to_string_lossy()
        .into_owned())
}

#[cfg(windows)]
fn trim_separators(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let trimmed = text.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        path.to_path_buf()
    } else {
        PathBuf::from(trimmed)
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(not(windows))]
pub fn create_directory_junction(_link: &Path, _target: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Directory junctions are implemented for Windows only",
    ))
}

#[cfg(not(windows))]
pub fn classify(_path: &Path) -> io::Result<LinkKind> {
    Ok(LinkKind::Plain)
}

#[cfg(not(windows))]
pub fn remove_directory_junction(path: &Path) -> io::Result<Removal> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!(
            "Junction removal is implemented for Windows only ({})",
            path.display()
        ),
    ))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock is after unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("diskpilot-junction-{stamp}"));
        fs::create_dir_all(&path).expect("create isolated junction test directory");
        path
    }

    #[test]
    fn junction_reads_back_its_target_and_survives_link_removal() {
        let root = temp_dir();
        let target = root.join("data");
        fs::create_dir(&target).expect("create target folder");
        fs::write(target.join("keep.txt"), b"payload").expect("create test file");
        let link = root.join("link");

        create_directory_junction(&link, &target).expect("create junction");
        assert_eq!(
            classify(&link).expect("classify junction"),
            LinkKind::Junction {
                target: target.clone()
            }
        );
        assert_eq!(
            fs::read(link.join("keep.txt")).expect("read through junction"),
            b"payload"
        );

        let removal = remove_directory_junction(&link).expect("remove junction");
        assert!(removal.target_present);
        assert!(!link.exists());
        assert_eq!(
            fs::read(target.join("keep.txt")).expect("target data preserved"),
            b"payload"
        );
        fs::remove_dir_all(root).expect("remove test directories");
    }

    #[test]
    fn removal_refuses_a_plain_folder_and_keeps_its_contents() {
        let root = temp_dir();
        let plain = root.join("plain");
        fs::create_dir(&plain).expect("create plain folder");
        fs::write(plain.join("keep.txt"), b"payload").expect("create test file");

        let error = remove_directory_junction(&plain).expect_err("plain folder must be refused");
        assert!(error.to_string().contains("normal folder"));
        assert_eq!(fs::read(plain.join("keep.txt")).unwrap(), b"payload");

        let missing = root.join("gone");
        assert!(remove_directory_junction(&missing).is_err());
        fs::remove_dir_all(root).expect("remove test directories");
    }

    #[test]
    fn creation_refuses_existing_paths_and_unusable_targets() {
        let root = temp_dir();
        let target = root.join("data");
        fs::create_dir(&target).expect("create target folder");
        let link = root.join("link");
        fs::create_dir(&link).expect("create placeholder folder");

        assert!(create_directory_junction(&link, &target).is_err());
        assert!(matches!(
            classify(&link).expect("classify placeholder"),
            LinkKind::Plain
        ));
        assert!(link.exists());

        fs::remove_dir(&link).expect("remove placeholder folder");
        assert!(create_directory_junction(&link, &root.join("missing")).is_err());
        assert!(!link.exists());
        fs::remove_dir_all(root).expect("remove test directories");
    }

    #[test]
    fn buffer_matches_the_documented_mount_point_layout() {
        let buffer = mount_point_buffer("\\??\\D:\\UserData\\Downloads", "D:\\UserData\\Downloads")
            .expect("build reparse buffer");
        assert_eq!(read_u32(&buffer, 0), mount_point_tag());
        assert_eq!(read_u16(&buffer, 8), 0);
        assert_eq!(read_u16(&buffer, 10), 50);
        assert_eq!(read_u16(&buffer, 12), 52);
        assert_eq!(read_u16(&buffer, 14), 42);
        assert_eq!(buffer.len(), 8 + 8 + 52 + 44);
        assert_eq!(
            read_path(&buffer[16..], 52, 42).as_deref(),
            Some("D:\\UserData\\Downloads")
        );
        assert_eq!(
            read_path(&buffer[16..], 0, 50).as_deref(),
            Some("\\??\\D:\\UserData\\Downloads")
        );
    }
}
