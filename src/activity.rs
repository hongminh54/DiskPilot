//! Persistent record of operations that moved, or could have moved, user data.
//!
//! Entries are stored as `[[entry]]` tables in the same config folder as
//! `settings.toml`, rewritten as a bounded tail so the file cannot grow without limit.

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::PathBuf,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

pub const MAX_ENTRIES: usize = 300;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    #[default]
    Scan,
    Move,
    JunctionRemove,
    Automation,
    Cleanup,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    #[default]
    Info,
    Success,
    Partial,
    Cancelled,
    Failed,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Scan => "Scan",
            Action::Move => "Move",
            Action::JunctionRemove => "Junction removed",
            Action::Automation => "Automation",
            Action::Cleanup => "Cleanup",
        }
    }
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Info => "Info",
            Status::Success => "Completed",
            Status::Partial => "Partial",
            Status::Cancelled => "Cancelled",
            Status::Failed => "Failed",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub at: i64,
    pub action: Action,
    pub status: Status,
    pub path: String,
    pub target: String,
    pub bytes: u64,
    pub files: u64,
    pub message: String,
}

impl Entry {
    pub fn new(action: Action, status: Status, message: impl Into<String>) -> Self {
        Self {
            at: now_secs(),
            action,
            status,
            message: message.into(),
            ..Self::default()
        }
    }
}

#[derive(Serialize, Deserialize)]
struct LogFile {
    #[serde(default)]
    entry: Vec<Entry>,
}

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

fn path() -> io::Result<PathBuf> {
    let dirs = ProjectDirs::from("", "DiskPilot", "DiskPilot")
        .ok_or_else(|| io::Error::other("Could not locate the settings directory"))?;
    Ok(dirs.config_dir().join("activity.toml"))
}

pub fn load() -> io::Result<Vec<Entry>> {
    let file_path = path()?;
    let text = match fs::read_to_string(&file_path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let parsed: LogFile = match toml::from_str(&text) {
        Ok(parsed) => parsed,
        Err(error) => {
            tracing::warn!(%error, "Activity history is malformed and will be replaced");
            return Ok(Vec::new());
        }
    };
    Ok(tail(&parsed.entry).to_vec())
}

pub fn save(entries: &[Entry]) -> io::Result<()> {
    let file_path = path()?;
    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(&LogFile {
        entry: tail(entries).to_vec(),
    })
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    crate::persistence::write_atomic(&file_path, text.as_bytes())
}

/// Drops the oldest entries so the history file stays bounded.
fn tail(entries: &[Entry]) -> &[Entry] {
    let start = entries.len().saturating_sub(MAX_ENTRIES);
    &entries[start..]
}

/// Renders `2026-12-08 15:04` in the machine's local time.
pub fn format_time(unix_secs: i64) -> String {
    format_time_with_offset(unix_secs, local_offset_secs() as i64)
}

fn format_time_with_offset(unix_secs: i64, offset_secs: i64) -> String {
    let local = unix_secs + offset_secs;
    let days = local.div_euclid(86_400);
    let seconds = local.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        seconds / 3_600,
        (seconds % 3_600) / 60
    )
}

#[cfg(windows)]
fn local_offset_secs() -> i32 {
    static OFFSET: OnceLock<i32> = OnceLock::new();
    *OFFSET.get_or_init(|| {
        use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
        let mut information = TIME_ZONE_INFORMATION::default();
        let kind = unsafe { GetTimeZoneInformation(&mut information) };
        // Windows reports the bias as minutes to add to local time to reach UTC.
        let bias = information.Bias
            + if kind == 2 {
                information.DaylightBias
            } else {
                information.StandardBias
            };
        -bias * 60
    })
}

#[cfg(not(windows))]
fn local_offset_secs() -> i32 {
    0
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let mut z = days + 719_468;
    if z < 0 {
        z -= 146_096;
    }
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_match_the_gregorian_calendar() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(10_957), (2000, 1, 1));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
        assert_eq!(civil_from_days(20_454), (2026, 1, 1));
        assert_eq!(civil_from_days(20_795), (2026, 12, 8));
        assert_eq!(civil_from_days(20_819), (2027, 1, 1));
    }

    #[test]
    fn renders_seconds_as_local_date_and_clock() {
        // 1_797_375_840 is 2026-12-15 23:04 UTC.
        assert_eq!(
            format_time_with_offset(1_797_375_840, 0),
            "2026-12-15 23:04".to_owned()
        );
        assert_eq!(
            format_time_with_offset(1_797_375_840, 7 * 3_600),
            "2026-12-16 06:04".to_owned()
        );
        assert_eq!(
            format_time_with_offset(1_797_375_840, -8 * 3_600),
            "2026-12-15 15:04".to_owned()
        );
        assert_eq!(format_time_with_offset(0, 0), "1970-01-01 00:00".to_owned());
        assert_eq!(
            format_time(1_797_375_840).len(),
            "2026-12-15 23:04".len(),
            "the live local time renders in the same shape"
        );
    }

    #[test]
    fn entries_survive_a_serialization_round_trip() {
        let entries = vec![
            Entry {
                at: 1_797_375_840,
                action: Action::Move,
                status: Status::Success,
                path: r"C:\Users\you\Downloads".to_owned(),
                target: r"D:\UserData\Downloads".to_owned(),
                bytes: 4_200_000_000,
                files: 812,
                message: "Moved and verified".to_owned(),
            },
            Entry::new(Action::Scan, Status::Cancelled, "Scan stopped early"),
        ];
        let text = toml::to_string_pretty(&LogFile {
            entry: entries.clone(),
        })
        .expect("serialize");
        let parsed: LogFile = toml::from_str(&text).expect("parse");
        assert_eq!(parsed.entry.len(), 2);
        assert_eq!(parsed.entry[0].action, Action::Move);
        assert_eq!(parsed.entry[0].status, Status::Success);
        assert_eq!(parsed.entry[0].files, 812);
        assert_eq!(parsed.entry[0].bytes, 4_200_000_000);
        assert_eq!(parsed.entry[1].status, Status::Cancelled);
        assert_eq!(parsed.entry[1].action, Action::Scan);
        assert!(parsed.entry[1].at > 0, "a new entry carries a timestamp");
    }

    #[test]
    fn truncates_oldest_entries_to_the_bound() {
        let entries: Vec<Entry> = (0..(MAX_ENTRIES + 25))
            .map(|index| Entry::new(Action::Scan, Status::Info, format!("entry {index}")))
            .collect();
        let kept = tail(&entries);
        assert_eq!(kept.len(), MAX_ENTRIES);
        assert_eq!(kept[0].message, "entry 25");
        assert_eq!(kept.last().expect("kept entries").message, "entry 324");
        assert_eq!(
            tail(&entries[..3]).len(),
            3,
            "a short history is kept whole"
        );
        assert!(tail(&[]).is_empty());
    }

    #[test]
    fn labels_describe_each_outcome() {
        assert_eq!(Action::JunctionRemove.label(), "Junction removed");
        assert_eq!(Action::Automation.label(), "Automation");
        assert_eq!(Status::Partial.label(), "Partial");
        assert_eq!(Status::Success.label(), "Completed");
        assert_eq!(Action::default(), Action::Scan);
        assert_eq!(Status::default(), Status::Info);
    }
}
