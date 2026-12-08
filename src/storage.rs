use std::io;

#[derive(Clone, Debug)]
pub struct DriveInfo {
    pub root: String,
    pub label: String,
    pub drive_type: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct VolumeInfo {
    pub root: String,
    pub file_system: String,
    pub drive_type: u32,
}

impl VolumeInfo {
    pub fn is_fixed(&self) -> bool {
        self.drive_type == DRIVE_FIXED
    }

    pub fn supports_reparse_points(&self) -> bool {
        matches!(
            self.file_system.to_ascii_uppercase().as_str(),
            "NTFS" | "REFS"
        )
    }
}

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOTE: u32 = 4;

pub fn drive_type_label(kind: u32) -> &'static str {
    match kind {
        DRIVE_FIXED => "Fixed drive",
        DRIVE_REMOVABLE => "Removable drive",
        DRIVE_REMOTE => "Network drive",
        _ => "Other drive",
    }
}

impl DriveInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.free_bytes)
    }

    pub fn used_percent(&self) -> f64 {
        if self.total_bytes == 0 {
            0.0
        } else {
            self.used_bytes() as f64 * 100.0 / self.total_bytes as f64
        }
    }
}

#[cfg(windows)]
pub fn list_drives() -> io::Result<Vec<DriveInfo>> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };

    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut drives = Vec::new();
    for index in 0..26 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = char::from(b'A' + index as u8);
        let root = format!("{letter}:\\");
        let root_wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
        let mut available = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        if unsafe {
            GetDiskFreeSpaceExW(
                root_wide.as_ptr(),
                &mut available,
                &mut total,
                &mut total_free,
            )
        } == 0
        {
            tracing::debug!(%root, error = %io::Error::last_os_error(), "Skipping inaccessible drive");
            continue;
        }

        let mut label_buffer = [0u16; 261];
        let mut file_system = [0u16; 261];
        let label = if unsafe {
            GetVolumeInformationW(
                root_wide.as_ptr(),
                label_buffer.as_mut_ptr(),
                label_buffer.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                file_system.as_mut_ptr(),
                file_system.len() as u32,
            )
        } != 0
        {
            let end = label_buffer
                .iter()
                .position(|ch| *ch == 0)
                .unwrap_or(label_buffer.len());
            let name = OsString::from_wide(&label_buffer[..end])
                .to_string_lossy()
                .into_owned();
            if name.is_empty() {
                "Local volume".to_owned()
            } else {
                name
            }
        } else {
            "Local volume".to_owned()
        };

        let kind = unsafe { GetDriveTypeW(root_wide.as_ptr()) };
        drives.push(DriveInfo {
            root,
            label,
            drive_type: drive_type_label(kind).to_owned(),
            total_bytes: total,
            free_bytes: total_free.min(total),
        });
    }
    Ok(drives)
}

#[cfg(not(windows))]
pub fn list_drives() -> io::Result<Vec<DriveInfo>> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Drive enumeration is currently implemented for Windows only",
    ))
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut amount = bytes as f64;
    let mut unit = 0;
    while amount >= 1024.0 && unit < UNITS.len() - 1 {
        amount /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{amount:.1} {}", UNITS[unit])
    }
}

#[cfg(windows)]
fn volume_wide(path: &std::path::Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetVolumePathNameW;

    let path_wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut volume = vec![0u16; 32_768];
    if unsafe { GetVolumePathNameW(path_wide.as_ptr(), volume.as_mut_ptr(), volume.len() as u32) }
        == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(volume)
}

#[cfg(windows)]
fn wide_to_string(wide: &[u16]) -> String {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};

    let end = wide.iter().position(|ch| *ch == 0).unwrap_or(wide.len());
    OsString::from_wide(&wide[..end])
        .to_string_lossy()
        .into_owned()
}

#[cfg(windows)]
pub fn volume_info_for_path(path: &std::path::Path) -> io::Result<VolumeInfo> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumeInformationW};

    let volume = volume_wide(path)?;
    let mut file_system = [0u16; 261];
    if unsafe {
        GetVolumeInformationW(
            volume.as_ptr(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            file_system.as_mut_ptr(),
            file_system.len() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(VolumeInfo {
        root: wide_to_string(&volume),
        file_system: wide_to_string(&file_system),
        drive_type: unsafe { GetDriveTypeW(volume.as_ptr()) },
    })
}

#[cfg(windows)]
pub fn free_bytes_for_path(path: &std::path::Path) -> io::Result<u64> {
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW};

    let volume = volume_wide(path)?;
    let drive_type = unsafe { GetDriveTypeW(volume.as_ptr()) };
    if !matches!(drive_type, DRIVE_REMOVABLE | DRIVE_FIXED) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Only fixed and removable local drives are supported as destinations",
        ));
    }
    let mut available = 0u64;
    if unsafe {
        GetDiskFreeSpaceExW(
            volume.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(available)
}

#[cfg(windows)]
pub fn same_volume(first: &std::path::Path, second: &std::path::Path) -> io::Result<bool> {
    Ok(wide_to_string(&volume_wide(first)?).to_lowercase()
        == wide_to_string(&volume_wide(second)?).to_lowercase())
}

#[cfg(not(windows))]
pub fn free_bytes_for_path(_path: &std::path::Path) -> io::Result<u64> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Destination capacity checks are implemented for Windows only",
    ))
}

#[cfg(not(windows))]
pub fn same_volume(_first: &std::path::Path, _second: &std::path::Path) -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Volume comparison is implemented for Windows only",
    ))
}

#[cfg(not(windows))]
pub fn volume_info_for_path(_path: &std::path::Path) -> io::Result<VolumeInfo> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Volume queries are implemented for Windows only",
    ))
}

#[cfg(test)]
mod tests {
    use super::{DriveInfo, drive_type_label, format_bytes};

    #[test]
    fn labels_drive_types_and_detects_reparse_support() {
        assert_eq!(drive_type_label(3), "Fixed drive");
        assert_eq!(drive_type_label(2), "Removable drive");
        assert_eq!(drive_type_label(4), "Network drive");
        assert_eq!(drive_type_label(9), "Other drive");
        let ntfs = super::VolumeInfo {
            root: "C:\\".to_owned(),
            file_system: "NTFS".to_owned(),
            drive_type: 3,
        };
        assert!(ntfs.supports_reparse_points());
        assert!(ntfs.is_fixed());
        let exfat = super::VolumeInfo {
            root: "E:\\".to_owned(),
            file_system: "exFAT".to_owned(),
            drive_type: 2,
        };
        assert!(!exfat.supports_reparse_points());
        assert!(!exfat.is_fixed());
    }

    #[test]
    fn computes_used_space_without_underflow() {
        let drive = DriveInfo {
            root: "C:\\".to_owned(),
            label: "System".to_owned(),
            drive_type: "Fixed drive".to_owned(),
            total_bytes: 100,
            free_bytes: 120,
        };
        assert_eq!(drive.used_bytes(), 0);
        assert_eq!(drive.used_percent(), 0.0);
    }

    #[test]
    fn reports_used_percentage_for_capacity() {
        let drive = DriveInfo {
            root: "D:\\".to_owned(),
            label: "Data".to_owned(),
            drive_type: "Fixed drive".to_owned(),
            total_bytes: 1000,
            free_bytes: 250,
        };
        assert_eq!(drive.used_bytes(), 750);
        assert_eq!(drive.used_percent(), 75.0);
    }

    #[test]
    fn formats_byte_counts_in_binary_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
    }
}
