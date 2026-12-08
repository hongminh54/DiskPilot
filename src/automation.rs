//! Free-space watching and rule-based relocation suggestions.
//!
//! This module only reads volume metadata and folder existence. It never copies,
//! deletes, or links anything; a suggestion still has to pass the relocation plan
//! step and the user's confirmation.

use crate::{
    config::RelocationRule,
    storage::{self, DriveInfo},
};
use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    thread,
    time::{Duration, SystemTime},
};

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Healthy,
    Warning,
    Critical,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Healthy => "Healthy",
            Level::Warning => "Low space",
            Level::Critical => "Critical",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DriveStatus {
    pub root: String,
    pub label: String,
    pub free_bytes: u64,
    pub total_bytes: u64,
    pub level: Level,
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub rule: String,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub junction: bool,
    pub drive_level: Level,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct Blocked {
    pub rule: String,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub at: SystemTime,
    pub drives: Vec<DriveStatus>,
    pub candidates: Vec<Candidate>,
    pub blocked: Vec<Blocked>,
}

impl Report {
    pub fn alert_count(&self) -> usize {
        self.drives
            .iter()
            .filter(|drive| drive.level != Level::Healthy)
            .count()
    }

    /// Changes only when the set of alarming drives changes, so the history stays useful.
    pub fn alert_signature(&self) -> String {
        let mut parts: Vec<String> = self
            .drives
            .iter()
            .filter(|drive| drive.level != Level::Healthy)
            .map(|drive| format!("{}={}", drive.root.to_uppercase(), drive.level.label()))
            .collect();
        parts.sort();
        parts.join(",")
    }
}

#[derive(Clone, Debug)]
pub struct WatchPlan {
    pub rules: Vec<RelocationRule>,
    pub warning_free_gb: u64,
    pub critical_free_gb: u64,
    pub reserve_free_gb: u64,
}

impl WatchPlan {
    pub fn from_config(config: &crate::config::AppConfig) -> Self {
        Self {
            rules: config
                .automation
                .rules
                .iter()
                .filter(|rule| rule.enabled)
                .cloned()
                .collect(),
            warning_free_gb: config.automation.warning_free_gb,
            critical_free_gb: config.automation.critical_free_gb,
            reserve_free_gb: config.automation.destination_reserve_gb,
        }
    }
}

pub fn drive_level(free_bytes: u64, plan: &WatchPlan) -> Level {
    if free_bytes <= plan.critical_free_gb.saturating_mul(GIB) {
        Level::Critical
    } else if free_bytes <= plan.warning_free_gb.saturating_mul(GIB) {
        Level::Warning
    } else {
        Level::Healthy
    }
}

/// Returns one status per drive that an enabled rule reads from.
pub fn watched_drives(drives: &[DriveInfo], plan: &WatchPlan) -> Vec<DriveStatus> {
    let mut statuses = Vec::new();
    for rule in &plan.rules {
        let Some(letter) = drive_letter(&rule.source) else {
            continue;
        };
        if statuses
            .iter()
            .any(|status: &DriveStatus| status.root.eq_ignore_ascii_case(&format!("{letter}:")))
        {
            continue;
        }
        let Some(drive) = drives.iter().find(|drive| {
            drive
                .root
                .trim_end_matches(['\\', ':'])
                .eq_ignore_ascii_case(&letter.to_string())
        }) else {
            continue;
        };
        statuses.push(DriveStatus {
            root: drive.root.trim_end_matches(['\\']).to_owned(),
            label: drive.label.clone(),
            free_bytes: drive.free_bytes,
            total_bytes: drive.total_bytes,
            level: drive_level(drive.free_bytes, plan),
        });
    }
    statuses.sort_by(|left, right| {
        (match right.level {
            Level::Critical => 2,
            Level::Warning => 1,
            Level::Healthy => 0,
        })
        .cmp(
            &(match left.level {
                Level::Critical => 2,
                Level::Warning => 1,
                Level::Healthy => 0,
            }),
        )
        .then_with(|| left.root.cmp(&right.root))
    });
    statuses
}

/// Checks each rule against cheap folder and volume facts. Folder sizes are deliberately
/// not measured here; the plan step does that when the user asks for it.
pub fn assess_rules(
    drives: &[DriveInfo],
    statuses: &[DriveStatus],
    plan: &WatchPlan,
) -> (Vec<Candidate>, Vec<Blocked>) {
    let mut candidates = Vec::new();
    let mut blocked = Vec::new();
    for rule in &plan.rules {
        let Some(status) = statuses.iter().find(|status| {
            status
                .root
                .eq_ignore_ascii_case(&rule_source_root(rule).to_uppercase())
        }) else {
            blocked.push(Blocked {
                rule: rule_name(rule),
                reason: format!(
                    "{} is not an accessible drive, so it cannot be watched.",
                    rule_source_root(rule)
                ),
            });
            continue;
        };
        if status.level == Level::Healthy {
            continue;
        }
        match assess_rule(rule, drives, plan, status) {
            Ok(candidate) => candidates.push(candidate),
            Err(reason) => blocked.push(Blocked {
                rule: rule_name(rule),
                reason,
            }),
        }
    }
    candidates.sort_by_key(|candidate| {
        (
            match candidate.drive_level {
                Level::Critical => 0,
                Level::Warning => 1,
                Level::Healthy => 2,
            },
            candidate.rule.clone(),
        )
    });
    (candidates, blocked)
}

fn assess_rule(
    rule: &RelocationRule,
    drives: &[DriveInfo],
    plan: &WatchPlan,
    status: &DriveStatus,
) -> Result<Candidate, String> {
    let name = rule_name(rule);
    let folder_name = validate_paths(rule).map_err(|reason| format!("{name}: {reason}"))?;
    let destination = rule.destination.join(&folder_name);
    if same_drive(&rule.source, &rule.destination) {
        return Err(format!(
            "{name}: the source and destination are both on one drive, so no space is freed."
        ));
    }
    let destination_free = destination_free_bytes(&rule.destination, drives).ok_or_else(|| {
        format!(
            "{name}: the destination drive for {} is not available right now.",
            rule.destination.display()
        )
    })?;
    let reserve = plan.reserve_free_gb.saturating_mul(GIB);
    if destination_free <= reserve {
        return Err(format!(
            "{name}: {} has only {}, which is at or below the {} GB reserve for the destination.",
            rule.destination.display(),
            storage::format_bytes(destination_free),
            plan.reserve_free_gb
        ));
    }
    if rule.junction {
        junction_ready(&rule.source, &destination).map_err(|reason| format!("{name}: {reason}"))?;
    }
    Ok(Candidate {
        rule: name,
        source: rule.source.clone(),
        destination,
        junction: rule.junction,
        drive_level: status.level,
        note: format!(
            "{} has {} free ({})",
            status.root,
            storage::format_bytes(status.free_bytes),
            status.level.label().to_lowercase()
        ),
    })
}

/// Confirms the two folders exist in the shape a move needs, without measuring sizes.
fn validate_paths(rule: &RelocationRule) -> Result<String, String> {
    let folder_name = rule
        .source
        .file_name()
        .ok_or_else(|| "the source path must be a folder, not a drive root.".to_owned())?
        .to_string_lossy()
        .into_owned();
    let metadata = std::fs::symlink_metadata(&rule.source).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("{} does not exist.", rule.source.display()),
        _ => format!("{} could not be read: {error}.", rule.source.display()),
    })?;
    if !metadata.is_dir() || crate::junction::is_reparse_point(&metadata) {
        return Err(format!(
            "{} is not a plain folder, so it will not be suggested.",
            rule.source.display()
        ));
    }
    if !rule.destination.is_dir() {
        return Err(format!(
            "the destination folder {} does not exist.",
            rule.destination.display()
        ));
    }
    if std::fs::symlink_metadata(rule.destination.join(&folder_name)).is_ok() {
        return Err(format!(
            "{} already contains a folder called {folder_name}, and DiskPilot never overwrites.",
            rule.destination.display()
        ));
    }
    Ok(folder_name)
}

fn destination_free_bytes(destination: &Path, drives: &[DriveInfo]) -> Option<u64> {
    let letter = drive_letter(destination)?;
    drives
        .iter()
        .find(|drive| {
            drive
                .root
                .trim_end_matches(['\\', ':'])
                .eq_ignore_ascii_case(&letter.to_string())
        })
        .map(|drive| drive.free_bytes)
}

fn junction_ready(source: &Path, destination: &Path) -> Result<(), String> {
    let source_volume = storage::volume_info_for_path(source)
        .map_err(|error| format!("the source volume could not be checked: {error}"))?;
    if !source_volume.supports_reparse_points() {
        return Err(format!(
            "{} is {}, which cannot store a junction. Turn the junction option off for this rule.",
            source_volume.root, source_volume.file_system
        ));
    }
    let destination_volume = storage::volume_info_for_path(destination)
        .map_err(|error| format!("the destination volume could not be checked: {error}"))?;
    if !destination_volume.is_fixed() || !destination_volume.supports_reparse_points() {
        return Err(format!(
            "a junction needs a fixed NTFS or ReFS destination, but {} is on {} ({}).",
            destination.display(),
            destination_volume.root,
            storage::drive_type_label(destination_volume.drive_type)
        ));
    }
    Ok(())
}

pub fn evaluate(drives: &[DriveInfo], plan: &WatchPlan) -> Report {
    let drives_seen = watched_drives(drives, plan);
    let (candidates, blocked) = assess_rules(drives, &drives_seen, plan);
    Report {
        at: SystemTime::now(),
        drives: drives_seen,
        candidates,
        blocked,
    }
}

pub fn run_once(plan: &WatchPlan) -> io::Result<Report> {
    let drives = storage::list_drives()?;
    Ok(evaluate(&drives, plan))
}

/// Signalling shutdown is enough: the worker wakes on the closed channel and returns.
/// Joining here could hold up the UI behind a slow drive query.
pub struct Watcher {
    control: Option<Sender<()>>,
}

impl Watcher {
    pub fn stop(&mut self) {
        self.control = None;
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn start(plan: WatchPlan, interval: Duration, sender: Sender<io::Result<Report>>) -> Watcher {
    let (control, stop) = mpsc::channel::<()>();
    thread::spawn(move || {
        while stop.try_recv().is_err() {
            let report = run_once(&plan);
            if sender.send(report).is_err() {
                break;
            }
            match stop.recv_timeout(interval) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    });
    Watcher {
        control: Some(control),
    }
}

fn rule_name(rule: &RelocationRule) -> String {
    if rule.name.trim().is_empty() {
        rule.source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Unnamed rule".to_owned())
    } else {
        rule.name.trim().to_owned()
    }
}

fn rule_source_root(rule: &RelocationRule) -> String {
    drive_letter(&rule.source)
        .map(|letter| format!("{letter}:"))
        .unwrap_or_default()
}

fn drive_letter(path: &Path) -> Option<char> {
    let text = path.to_string_lossy();
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        Some(bytes[0].to_ascii_uppercase() as char)
    } else {
        None
    }
}

fn same_drive(first: &Path, second: &Path) -> bool {
    match (drive_letter(first), drive_letter(second)) {
        (Some(left), Some(right)) => left == right,
        _ => storage::same_volume(first, second).unwrap_or(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn drive(root: &str, free_bytes: u64) -> DriveInfo {
        DriveInfo {
            root: root.to_owned(),
            label: "Test".to_owned(),
            drive_type: "Fixed drive".to_owned(),
            total_bytes: 250 * GIB,
            free_bytes,
        }
    }

    fn plan(rules: Vec<RelocationRule>) -> WatchPlan {
        WatchPlan {
            rules,
            warning_free_gb: 15,
            critical_free_gb: 8,
            reserve_free_gb: 20,
        }
    }

    fn rule(source: &str, destination: &str) -> RelocationRule {
        RelocationRule {
            name: "Downloads".to_owned(),
            source: PathBuf::from(source),
            destination: PathBuf::from(destination),
            junction: false,
            enabled: true,
        }
    }

    fn temp_dir() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock is after unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("diskpilot-automation-{stamp}"));
        fs::create_dir_all(&path).expect("create isolated automation test directory");
        path
    }

    #[test]
    fn levels_follow_the_gigabyte_thresholds() {
        let plan = plan(Vec::new());
        assert_eq!(drive_level(3 * GIB, &plan), Level::Critical);
        assert_eq!(drive_level(8 * GIB, &plan), Level::Critical);
        assert_eq!(drive_level(9 * GIB, &plan), Level::Warning);
        assert_eq!(drive_level(15 * GIB, &plan), Level::Warning);
        assert_eq!(drive_level(16 * GIB, &plan), Level::Healthy);
    }

    #[test]
    fn watches_only_the_drives_the_rules_read_from() {
        let drives = vec![drive("C:\\", 5 * GIB), drive("D:\\", 900 * GIB)];
        let rules = vec![
            rule(r"C:\Users\you\Downloads", r"D:\UserData"),
            rule(r"C:\Users\you\Documents", r"D:\UserData"),
            rule(r"D:\Games\Steam", r"C:\Games"),
        ];
        let statuses = watched_drives(&drives, &plan(rules));
        assert_eq!(
            statuses.len(),
            2,
            "rules on the same drive must not duplicate"
        );
        assert_eq!(statuses[0].root, "C:", "the alarming drive comes first");
        assert_eq!(statuses[0].level, Level::Critical);
        assert_eq!(statuses[1].root, "D:");
        assert_eq!(statuses[1].level, Level::Healthy);
    }

    #[test]
    fn healthy_drives_produce_no_suggestions() {
        let drives = vec![drive("C:\\", 120 * GIB)];
        let plan = plan(vec![rule(r"C:\x", r"D:\y")]);
        let statuses = watched_drives(&drives, &plan);
        let (candidates, blocked) = assess_rules(&drives, &statuses, &plan);
        assert!(candidates.is_empty());
        assert!(blocked.is_empty(), "a healthy drive is not a problem");
        assert_eq!(
            Report {
                at: SystemTime::now(),
                drives: statuses,
                candidates,
                blocked
            }
            .alert_count(),
            0
        );
    }

    #[test]
    fn alert_signature_only_changes_when_a_drive_starts_or_stops_alarming() {
        let drives = vec![drive("C:\\", 2 * GIB), drive("D:\\", 3 * GIB)];
        let plan = plan(vec![rule(r"C:\x", r"D:\y"), rule(r"D:\z", r"C:\w")]);
        let report = evaluate(&drives, &plan);
        assert_eq!(report.alert_count(), 2);
        assert_eq!(
            report.alert_signature(),
            evaluate(&drives, &plan).alert_signature()
        );
        let calmer = vec![drive("C:\\", 2 * GIB), drive("D:\\", 900 * GIB)];
        assert_ne!(
            evaluate(&calmer, &plan).alert_signature(),
            report.alert_signature()
        );
        assert_eq!(evaluate(&calmer, &plan).alert_count(), 1);
    }

    #[test]
    fn folder_shape_problems_block_a_suggestion() {
        let root = temp_dir();
        let source = root.join("Downloads");
        let destination = root.join("elsewhere");
        fs::create_dir(&source).expect("create source folder");
        fs::create_dir(&destination).expect("create destination folder");
        assert_eq!(
            validate_paths(&rule(
                &source.to_string_lossy(),
                &destination.to_string_lossy()
            ))
            .expect("a plain pair is usable"),
            "Downloads".to_owned()
        );

        fs::create_dir(destination.join("Downloads")).expect("create conflicting folder");
        let conflict = rule(&source.to_string_lossy(), &destination.to_string_lossy());
        assert!(
            validate_paths(&conflict)
                .unwrap_err()
                .contains("already contains")
        );
        fs::remove_dir(destination.join("Downloads")).expect("remove conflict");

        let missing = rule(
            &root.join("Gone").to_string_lossy(),
            &destination.to_string_lossy(),
        );
        assert!(
            validate_paths(&missing)
                .unwrap_err()
                .contains("does not exist")
        );

        let linked = root.join("link");
        if crate::junction::create_directory_junction(&linked, &source)
            .map(|_| {
                let linked_rule = rule(&linked.to_string_lossy(), &destination.to_string_lossy());
                assert!(
                    validate_paths(&linked_rule)
                        .unwrap_err()
                        .contains("not a plain folder")
                );
                crate::junction::remove_directory_junction(&linked).expect("remove test junction");
            })
            .is_err()
        {
            eprintln!("junctions unavailable here; the link check was not exercised");
        }

        let rooted = rule("C:\\", &destination.to_string_lossy());
        assert!(validate_paths(&rooted).unwrap_err().contains("drive root"));
        fs::remove_dir_all(root).expect("remove test directories");
    }

    #[test]
    fn same_drive_and_unavailable_destinations_are_refused() {
        let root = temp_dir();
        let source = root.join("Downloads");
        fs::create_dir(&source).expect("create source folder");
        let letter = drive_letter(&source).expect("test path has a drive letter");
        let destination = root.join("elsewhere");
        fs::create_dir(&destination).expect("create destination folder");
        let rules = vec![rule(
            &source.to_string_lossy(),
            &destination.to_string_lossy(),
        )];
        let plan = plan(rules);
        let drives = vec![drive(&format!("{letter}:"), 2 * GIB)];
        let statuses = watched_drives(&drives, &plan);
        let (candidates, blocked) = assess_rules(&drives, &statuses, &plan);
        assert!(candidates.is_empty());
        assert_eq!(blocked.len(), 1);
        assert!(
            blocked[0].reason.contains("one drive"),
            "got {:?}",
            blocked[0]
        );
        fs::remove_dir_all(root).expect("remove test directories");
    }

    #[test]
    fn destination_capacity_comes_from_the_reported_drives() {
        let drives = vec![drive("C:\\", 40 * GIB), drive("D:\\", 7 * GIB)];
        assert_eq!(
            destination_free_bytes(Path::new(r"D:\UserData"), &drives),
            Some(7 * GIB)
        );
        assert_eq!(
            destination_free_bytes(Path::new(r"Z:\UserData"), &drives),
            None,
            "an unmounted drive letter must not be suggested"
        );
        assert_eq!(
            destination_free_bytes(Path::new(r"\\server\share"), &drives),
            None
        );
    }

    #[test]
    fn a_valid_cross_drive_pair_becomes_a_candidate() {
        let root = temp_dir();
        let source = root.join("Downloads");
        fs::create_dir(&source).expect("create source folder");
        fs::write(source.join("file.bin"), b"payload").expect("create test file");
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock is after unix epoch")
            .as_nanos();
        let destination = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("automation-test-{stamp}"));
        fs::create_dir_all(&destination).expect("create destination folder on the build volume");
        let Some(source_letter) = drive_letter(&source) else {
            unreachable!("temp path has a drive letter");
        };
        let destination_letter =
            drive_letter(&destination).expect("destination has a drive letter");
        if source_letter == destination_letter {
            eprintln!(
                "the temp folder and target/ share drive {source_letter}:; skipping cross-drive case"
            );
            fs::remove_dir_all(destination).expect("remove test destination");
            fs::remove_dir_all(root).expect("remove test directories");
            return;
        }
        let drives = vec![
            drive(&format!("{source_letter}:"), 2 * GIB),
            drive(&format!("{destination_letter}:"), 500 * GIB),
        ];
        let plan = plan(vec![rule(
            &source.to_string_lossy(),
            &destination.to_string_lossy(),
        )]);
        let statuses = watched_drives(&drives, &plan);
        let (candidates, blocked) = assess_rules(&drives, &statuses, &plan);
        assert!(blocked.is_empty(), "unexpected blocks: {blocked:?}");
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].destination, destination.join("Downloads"));
        assert_eq!(candidates[0].drive_level, Level::Critical);
        assert!(candidates[0].note.contains("free"));
        fs::remove_dir_all(destination).expect("remove test destination");
        fs::remove_dir_all(root).expect("remove test directories");
    }

    #[test]
    fn the_watcher_stops_when_its_handle_is_dropped() {
        let (sender, receiver) = mpsc::channel();
        let watcher = start(
            plan(vec![rule(r"C:\Users\you\Downloads", r"D:\UserData")]),
            Duration::from_millis(20),
            sender,
        );
        let first = receiver
            .recv_timeout(Duration::from_secs(30))
            .expect("the first check arrives");
        assert!(first.is_ok(), "capacity reporting must work: {first:?}");
        drop(watcher);
        for _ in 0..200 {
            match receiver.try_recv() {
                Err(mpsc::TryRecvError::Disconnected) => return,
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => thread::sleep(Duration::from_millis(20)),
            }
        }
        panic!("the worker kept running after its handle was dropped");
    }

    #[test]
    fn rule_names_fall_back_to_the_folder_name() {
        let unnamed = RelocationRule {
            name: "   ".to_owned(),
            source: PathBuf::from(r"C:\Users\you\Videos"),
            ..RelocationRule::default()
        };
        assert_eq!(rule_name(&unnamed), "Videos");
        assert_eq!(rule_source_root(&unnamed), "C:");
        assert_eq!(rule_name(&rule(r"C:\a\b", r"D:\c")), "Downloads");
        assert_eq!(drive_letter(Path::new(r"\\server\share")), None);
        assert!(drive_letter(Path::new("C:\\")).is_some());
    }
}
