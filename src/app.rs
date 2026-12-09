use crate::{
    activity::{self, Action, Entry, Status},
    automation::{self, Level, Report},
    cleanup::{self, Outcome as CleanupOutcome, Summary as CleanupSummary},
    config::AppConfig,
    junction::{self, LinkKind},
    relocation::{self, MovePhase, MovePlan, RelocationEvent},
    scanner::{self, ScanEvent, ScanProgress, ScanReport},
    storage::{self, DriveInfo},
    ui::{
        components::{self, Confirm, Tone},
        icons::Icon,
        theme::{Theme, ThemeMode},
        tokens::{self, Palette},
    },
};
use eframe::egui;
use std::{
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant, SystemTime},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Dashboard,
    Analyzer,
    Relocation,
    Cleanup,
    Automation,
    Settings,
    Activity,
}

pub struct DiskPilotApp {
    config: AppConfig,
    theme: Theme,
    palette: Palette,
    drives: Vec<DriveInfo>,
    page: Page,
    loading: bool,
    receiver: Option<Receiver<std::io::Result<Vec<DriveInfo>>>>,
    drive_message: String,
    settings_message: String,
    scan_path: String,
    scan_mode: ScanMode,
    scan_drive: String,
    last_scan_mode: ScanMode,
    scan_target: PathBuf,
    analyzer_search: String,
    analyzer_message: String,
    scan_receiver: Option<Receiver<ScanEvent>>,
    scan_cancel: Option<Arc<AtomicBool>>,
    scan_progress: ScanProgress,
    scan_report: Option<ScanReport>,
    scan_error: String,
    folder_picker: Option<Receiver<Option<PathBuf>>>,
    file_sort: FileSort,
    relocation_source: String,
    relocation_parent: String,
    relocation_receiver: Option<Receiver<RelocationEvent>>,
    relocation_cancel: Option<Arc<AtomicBool>>,
    relocation_plan: Option<MovePlan>,
    relocation_progress: String,
    relocation_message: String,
    relocation_picker: Option<Receiver<(RelocationPath, Option<PathBuf>)>>,
    confirm_move: bool,
    relocation_junction: bool,
    junction_path: String,
    junction_check: Option<Receiver<(PathBuf, Result<LinkKind, String>)>>,
    junction_info: Option<(PathBuf, LinkKind)>,
    junction_removal: Option<Receiver<(PathBuf, Result<junction::Removal, String>)>>,
    junction_message: String,
    confirm_junction_removal: bool,
    activity: Vec<Entry>,
    activity_error: String,
    activity_filter: ActivityFilter,
    activity_search: String,
    confirm_clear_activity: bool,
    automation_report: Option<Report>,
    automation_message: String,
    automation_check: Option<Receiver<io::Result<Report>>>,
    automation_watcher: Option<automation::Watcher>,
    automation_events: Option<Receiver<io::Result<Report>>>,
    last_alert_signature: String,
    rule_name: String,
    rule_source: String,
    rule_destination: String,
    rule_junction: bool,
    editing_rule: Option<usize>,
    confirm_rule_remove: Option<usize>,
    relocation_tone: Tone,
    junction_tone: Tone,
    cleanup_scan: Option<Receiver<Result<CleanupSummary, String>>>,
    cleanup_scan_cancel: Option<Arc<AtomicBool>>,
    cleanup_summary: Option<CleanupSummary>,
    cleanup_selected: Vec<std::path::PathBuf>,
    cleanup_message: String,
    cleanup_tone: Tone,
    confirm_cleanup: bool,
    cleanup_run: Option<Receiver<CleanupOutcome>>,
    cleanup_run_cancel: Option<Arc<AtomicBool>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActivityFilter {
    All,
    Moves,
    Scans,
    Junctions,
    Automation,
    Cleanups,
}

impl ActivityFilter {
    fn matches(self, entry: &Entry) -> bool {
        match self {
            ActivityFilter::All => true,
            ActivityFilter::Moves => entry.action == Action::Move,
            ActivityFilter::Scans => entry.action == Action::Scan,
            ActivityFilter::Junctions => entry.action == Action::JunctionRemove,
            ActivityFilter::Automation => entry.action == Action::Automation,
            ActivityFilter::Cleanups => entry.action == Action::Cleanup,
        }
    }
}

#[derive(Clone, Copy)]
enum RelocationPath {
    Source,
    Destination,
    Junction,
    RuleSource,
    RuleDestination,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileSort {
    Size,
    Name,
    Modified,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ScanMode {
    #[default]
    Folder,
    Drive,
}

impl ScanMode {
    fn label(self) -> &'static str {
        match self {
            ScanMode::Folder => "Folder scan",
            ScanMode::Drive => "Drive scan",
        }
    }
}

impl DiskPilotApp {
    pub fn new(config: AppConfig) -> Self {
        let theme_mode = config.theme;
        let theme = Theme::new(theme_mode);
        let palette = theme.palette;
        let mut app = Self {
            config,
            theme,
            palette,
            drives: Vec::new(),
            page: Page::Dashboard,
            loading: false,
            receiver: None,
            drive_message: String::new(),
            settings_message: String::new(),
            scan_path: String::new(),
            scan_mode: ScanMode::Folder,
            scan_drive: String::new(),
            last_scan_mode: ScanMode::Folder,
            scan_target: PathBuf::new(),
            analyzer_search: String::new(),
            analyzer_message: String::new(),
            scan_receiver: None,
            scan_cancel: None,
            scan_progress: ScanProgress::default(),
            scan_report: None,
            scan_error: String::new(),
            folder_picker: None,
            file_sort: FileSort::Size,
            relocation_source: String::new(),
            relocation_parent: String::new(),
            relocation_receiver: None,
            relocation_cancel: None,
            relocation_plan: None,
            relocation_progress: String::new(),
            relocation_message: String::new(),
            relocation_picker: None,
            confirm_move: false,
            relocation_junction: false,
            junction_path: String::new(),
            junction_check: None,
            junction_info: None,
            junction_removal: None,
            junction_message: String::new(),
            confirm_junction_removal: false,
            activity: Vec::new(),
            activity_error: String::new(),
            activity_filter: ActivityFilter::All,
            activity_search: String::new(),
            confirm_clear_activity: false,
            automation_report: None,
            automation_message: String::new(),
            automation_check: None,
            automation_watcher: None,
            automation_events: None,
            last_alert_signature: String::new(),
            rule_name: String::new(),
            rule_source: String::new(),
            rule_destination: String::new(),
            rule_junction: false,
            editing_rule: None,
            confirm_rule_remove: None,
            relocation_tone: Tone::Info,
            junction_tone: Tone::Info,
            cleanup_scan: None,
            cleanup_scan_cancel: None,
            cleanup_summary: None,
            cleanup_selected: Vec::new(),
            cleanup_message: String::new(),
            cleanup_tone: Tone::Info,
            confirm_cleanup: false,
            cleanup_run: None,
            cleanup_run_cancel: None,
        };
        match activity::load() {
            Ok(entries) => app.activity = entries,
            Err(error) => {
                app.activity_error = format!("Operation history could not be read: {error}");
                tracing::warn!(%error, "Activity history load failed");
            }
        }
        if app.config.automation.monitor_enabled {
            app.apply_automation_settings();
        }
        app.refresh_drives();
        app
    }

    fn refresh_drives(&mut self) {
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.loading = true;
        std::thread::spawn(move || {
            let _ = sender.send(storage::list_drives());
        });
    }

    fn poll_drives(&mut self) {
        let result = self.receiver.as_ref().map(Receiver::try_recv);
        match result {
            Some(Ok(Ok(drives))) => {
                self.drives = drives;
                self.loading = false;
                self.receiver = None;
                self.drive_message.clear();
            }
            Some(Ok(Err(error))) => {
                self.drive_message = format!("Could not read drive information: {error}");
                tracing::error!(%error, "Drive enumeration failed");
                self.loading = false;
                self.receiver = None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.drive_message = "Drive scan stopped unexpectedly.".to_owned();
                self.loading = false;
                self.receiver = None;
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    fn navigation(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        ui.add_space(tokens::space::LG);
        ui.horizontal(|ui| {
            crate::ui::icons::draw(
                ui,
                Icon::Drive,
                tokens::type_scale::SECTION_TITLE,
                palette.accent,
            );
            ui.label(components::emphasis(
                "DiskPilot",
                tokens::type_scale::CARD_TITLE,
                palette.text_primary,
            ));
        });
        components::caption(ui, &palette, "STORAGE MANAGER");
        ui.add_space(tokens::space::XXL);
        for (page, label, icon) in [
            (Page::Dashboard, "Dashboard", Icon::Dashboard),
            (Page::Analyzer, "Storage Analyzer", Icon::Analyzer),
            (Page::Relocation, "Smart Relocation", Icon::Move),
            (Page::Cleanup, "Safe Cleanup", Icon::Cleanup),
            (Page::Automation, "Automation", Icon::Automation),
            (Page::Activity, "Activity Log", Icon::Log),
            (Page::Settings, "Settings", Icon::Settings),
        ] {
            if components::navigation_item(ui, &palette, icon, label, self.page == page).clicked() {
                self.page = page;
            }
            ui.add_space(tokens::space::XS);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            components::caption(
                ui,
                &palette,
                format!("Version {}", env!("CARGO_PKG_VERSION")),
            );
            components::caption(ui, &palette, "Local data stays on this PC");
        });
    }

    fn dashboard(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        let loading = self.loading;
        components::Header::new("Dashboard")
            .icon(Icon::Dashboard)
            .description("A live view of your drives. DiskPilot does not scan files here.")
            .show(ui, &palette, |ui| {
                if loading {
                    ui.spinner();
                    ui.label(
                        egui::RichText::new("Reading drives…")
                            .size(tokens::type_scale::SECONDARY)
                            .color(palette.text_secondary),
                    );
                }
                let button = components::icon_button(
                    ui,
                    &palette,
                    Icon::Refresh,
                    "Re-read drive capacities from Windows",
                );
                if button.clicked() && !loading {
                    self.refresh_drives();
                }
            });
        if !self.drive_message.is_empty() {
            let message = self.drive_message.clone();
            components::banner(ui, &palette, Tone::Danger, message);
            ui.add_space(tokens::space::SM);
        }
        if !self.drives.is_empty() {
            let capacity = self
                .drives
                .iter()
                .map(|drive| drive.total_bytes)
                .fold(0_u64, u64::saturating_add);
            let available = self
                .drives
                .iter()
                .map(|drive| drive.free_bytes)
                .fold(0_u64, u64::saturating_add);
            let metric_columns = if ui.available_width() >= 520.0 { 3 } else { 1 };
            ui.columns(metric_columns, |columns| {
                let tiles = [
                    (
                        Icon::Drive,
                        "Detected drives",
                        self.drives.len().to_string(),
                    ),
                    (
                        Icon::Analyzer,
                        "Combined capacity",
                        storage::format_bytes(capacity),
                    ),
                    (
                        Icon::Success,
                        "Available space",
                        storage::format_bytes(available),
                    ),
                ];
                for (index, (icon, label, value)) in tiles.iter().enumerate() {
                    components::metric_tile(
                        &mut columns[index % metric_columns],
                        &palette,
                        *icon,
                        label,
                        value,
                    );
                }
            });
            components::caption(
                ui,
                &palette,
                "Capacity values are reported by Windows. They do not include a file scan.",
            );
        }
        ui.add_space(tokens::space::LG);
        components::section_title(ui, &palette, "Quick actions");
        ui.add_space(tokens::space::SM);

        ui.horizontal_wrapped(|ui| {
            for (page, icon, label) in [
                (Page::Analyzer, Icon::Analyzer, "Analyze a folder"),
                (Page::Analyzer, Icon::Drive, "Scan a drive"),
                (Page::Relocation, Icon::Move, "Relocate data"),
                (Page::Cleanup, Icon::Cleanup, "Review cleanup"),
            ] {
                if components::secondary_button_with_icon(ui, &palette, icon, label).clicked() {
                    if label == "Scan a drive" {
                        self.scan_mode = ScanMode::Drive;
                        if self.scan_drive.is_empty() {
                            self.scan_drive = self
                                .drives
                                .iter()
                                .find(|drive| {
                                    drive.root.trim_end_matches('\\').eq_ignore_ascii_case("C:")
                                        && matches!(
                                            drive.drive_type.as_str(),
                                            "Fixed drive" | "Removable drive"
                                        )
                                })
                                .or_else(|| {
                                    self.drives.iter().find(|drive| {
                                        matches!(
                                            drive.drive_type.as_str(),
                                            "Fixed drive" | "Removable drive"
                                        )
                                    })
                                })
                                .map(|drive| drive.root.clone())
                                .unwrap_or_default();
                        }
                    } else if label == "Analyze a folder" {
                        self.scan_mode = ScanMode::Folder;
                    }
                    self.page = page;
                }
            }
        });
        if self.drives.is_empty() {
            if self.loading {
                components::progress_line(ui, &palette, "Reading drive capacities from Windows…");
            } else {
                components::empty_state(
                    ui,
                    &palette,
                    Icon::Drive,
                    "No accessible drives were found",
                    "Check that Windows assigned drive letters and that this account can query them.",
                );
            }
            return;
        }
        ui.add_space(tokens::space::XXL);
        components::section_title(ui, &palette, "Storage overview");
        ui.add_space(tokens::space::SM);

        let system_drive = self
            .drives
            .iter()
            .find(|drive| drive.root.trim_end_matches('\\').eq_ignore_ascii_case("C:"));
        if let Some(drive) = system_drive {
            let free_percent = 100.0 - drive.used_percent();
            render_drive_card(ui, &palette, &self.config, drive, true);
            if free_percent <= self.config.warning_free_percent {
                let tone = if free_percent <= self.config.critical_free_percent {
                    Tone::Danger
                } else {
                    Tone::Warning
                };
                components::banner(
                    ui,
                    &palette,
                    tone,
                    "C: free space is below your configured threshold. Nothing is moved or \
                     removed until you review it.",
                );
                ui.add_space(tokens::space::SM);
                ui.horizontal(|ui| {
                    if components::primary_button(ui, &palette, "Analyze a folder").clicked() {
                        self.page = Page::Analyzer;
                    }
                    components::caption(
                        ui,
                        &palette,
                        "Choose folders to move or clean up; every change is confirmed first.",
                    );
                });
            }
        } else if !self.loading {
            components::banner(
                ui,
                &palette,
                Tone::Info,
                "Windows did not report a C: drive in this session.",
            );
        }

        let other_count = self
            .drives
            .iter()
            .filter(|drive| !drive.root.trim_end_matches('\\').eq_ignore_ascii_case("C:"))
            .count();
        if other_count > 0 {
            ui.add_space(tokens::space::LG);
            components::section_title(ui, &palette, "Other drives");
            let columns = if ui.available_width() >= 560.0 { 2 } else { 1 };
            ui.columns(columns, |columns_ui| {
                for (index, drive) in self
                    .drives
                    .iter()
                    .filter(|drive| !drive.root.trim_end_matches('\\').eq_ignore_ascii_case("C:"))
                    .enumerate()
                {
                    render_drive_card(
                        &mut columns_ui[index % columns],
                        &palette,
                        &self.config,
                        drive,
                        false,
                    );
                }
            });
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        components::Header::new("Settings")
            .icon(Icon::Settings)
            .description("Stored in the current Windows user's application config folder.")
            .show(ui, &palette, |ui| {
                if !self.settings_message.is_empty() {
                    components::caption(ui, &palette, self.settings_message.clone());
                }
            });
        let mut changed = false;
        let themes = [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System];
        let theme_labels: Vec<&str> = themes.iter().map(|mode| mode.label()).collect();
        let theme_index = themes
            .iter()
            .position(|mode| *mode == self.config.theme)
            .unwrap_or(0);

        let theme_choice = components::card(ui, &palette, false, |ui| {
            components::section_title(ui, &palette, "Appearance");
            ui.add_space(tokens::space::SM);
            let choice = components::form_row(ui, &palette, "Theme", |ui| {
                components::segmented(ui, &palette, &theme_labels, theme_index)
            });
            components::caption(
                ui,
                &palette,
                if self.config.theme == ThemeMode::System {
                    "Follows the Windows app-mode setting; DiskPilot re-checks it about every 30 seconds."
                } else {
                    "Applies to every page and component at once."
                },
            );
            choice
        });
        if let Some(index) = theme_choice {
            let mode = themes[index];
            self.config.theme = mode;
            self.theme.set_mode(mode);
            changed = true;
        }
        ui.add_space(tokens::space::MD);

        let warnings_changed = components::card(ui, &palette, false, |ui| {
            components::section_title(ui, &palette, "Capacity warnings");
            ui.add_space(tokens::space::SM);
            let mut edited = components::form_row(ui, &palette, "Warning at or below", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.config.warning_free_percent, 1.0..=50.0)
                        .suffix(" %"),
                )
                .changed()
            });
            edited |= components::form_row(ui, &palette, "Critical at or below", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.config.critical_free_percent, 1.0..=30.0)
                        .suffix(" %"),
                )
                .changed()
            });
            if self.config.critical_free_percent > self.config.warning_free_percent {
                self.config.critical_free_percent = self.config.warning_free_percent;
                edited = true;
            }
            components::caption(
                ui,
                &palette,
                "The Dashboard colours and low-space notices follow these two values.",
            );
            edited
        });
        changed |= warnings_changed;
        ui.add_space(tokens::space::MD);

        components::card(ui, &palette, false, |ui| {
            components::section_title(ui, &palette, "About DiskPilot");
            ui.add_space(tokens::space::SM);
            ui.horizontal(|ui| {
                components::caption(ui, &palette, "Version");
                ui.label(
                    egui::RichText::new(env!("CARGO_PKG_VERSION")).size(tokens::type_scale::BODY),
                );
            });
            components::caption(
                ui,
                &palette,
                "Disk capacity and file metadata are processed locally on this PC.",
            );
        });

        if changed {
            match self.commit_config() {
                Ok(()) => self.settings_message = "Settings saved.".to_owned(),
                Err(error) => {
                    self.settings_message = format!("Could not save settings: {error}");
                    tracing::error!(%error, "Settings save failed");
                }
            }
        }
        if !self.settings_message.is_empty() {
            ui.add_space(tokens::space::SM);
            components::banner(
                ui,
                &palette,
                if self.settings_message.starts_with("Could not") {
                    Tone::Danger
                } else {
                    Tone::Success
                },
                self.settings_message.clone(),
            );
        }
    }

    fn selected_scan_drive(&self) -> Option<&DriveInfo> {
        let supported = |drive: &&DriveInfo| {
            matches!(drive.drive_type.as_str(), "Fixed drive" | "Removable drive")
        };
        if self.scan_drive.is_empty() {
            self.drives
                .iter()
                .filter(supported)
                .find(|drive| drive.root.trim_end_matches('\\').eq_ignore_ascii_case("C:"))
                .or_else(|| self.drives.iter().filter(supported).next())
        } else {
            self.drives.iter().find(|drive| {
                drive.root.eq_ignore_ascii_case(&self.scan_drive)
                    && matches!(drive.drive_type.as_str(), "Fixed drive" | "Removable drive")
            })
        }
    }

    fn start_scan(&mut self) {
        if self.relocation_receiver.is_some() || self.relocation_plan.is_some() {
            self.scan_error =
                "Finish or cancel the relocation task before starting a scan.".to_owned();
            return;
        }
        let path = match self.scan_mode {
            ScanMode::Folder => {
                if self.scan_path.trim().is_empty() {
                    self.scan_error = "Choose or enter a folder path first.".to_owned();
                    return;
                }
                PathBuf::from(self.scan_path.trim())
            }
            ScanMode::Drive => {
                let Some(drive) = self.selected_scan_drive() else {
                    self.scan_error =
                        "Select an available fixed or removable drive to scan.".to_owned();
                    return;
                };
                PathBuf::from(&drive.root)
            }
        };
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let worker_path = path.clone();
        std::thread::spawn(move || scanner::scan_folder(worker_path, worker_cancel, sender));
        self.scan_receiver = Some(receiver);
        self.scan_cancel = Some(cancel);
        self.scan_target = path;
        self.scan_progress = ScanProgress::default();
        self.scan_report = None;
        self.scan_error.clear();
        self.analyzer_search.clear();
        self.analyzer_message.clear();
        self.last_scan_mode = self.scan_mode;
    }

    fn poll_scan(&mut self) {
        let mut finished = false;
        let mut logged: Option<Entry> = None;
        if let Some(receiver) = &self.scan_receiver {
            loop {
                match receiver.try_recv() {
                    Ok(ScanEvent::Progress(progress)) => self.scan_progress = progress,
                    Ok(ScanEvent::Finished(Ok(report))) => {
                        let cancelled = report.cancelled;
                        let mut entry = Entry::new(
                            Action::Scan,
                            if cancelled {
                                Status::Cancelled
                            } else {
                                Status::Success
                            },
                            if cancelled {
                                "Scan was cancelled; the results shown are partial."
                            } else {
                                "Folder scan finished. Only file metadata was read."
                            },
                        );
                        entry.path = report.root.to_string_lossy().into_owned();
                        entry.bytes = report.progress.bytes;
                        entry.files = report.progress.files;
                        logged = Some(entry);
                        self.scan_progress = report.progress.clone();
                        self.scan_report = Some(report);
                        finished = true;
                        break;
                    }
                    Ok(ScanEvent::Finished(Err(error))) => {
                        let mut entry = Entry::new(Action::Scan, Status::Failed, error.clone());
                        entry.path = self.scan_path.trim().to_owned();
                        logged = Some(entry);
                        self.scan_error = error;
                        finished = true;
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        let mut entry = Entry::new(
                            Action::Scan,
                            Status::Failed,
                            "The scanner stopped unexpectedly.",
                        );
                        entry.path = self.scan_path.trim().to_owned();
                        logged = Some(entry);
                        self.scan_error = "The scanner stopped unexpectedly.".to_owned();
                        finished = true;
                        break;
                    }
                }
            }
        }
        if finished {
            self.scan_receiver = None;
            self.scan_cancel = None;
        }
        if let Some(entry) = logged {
            self.log(entry);
        }

        if let Some(receiver) = &self.folder_picker {
            match receiver.try_recv() {
                Ok(Some(path)) => self.scan_path = path.to_string_lossy().into_owned(),
                Ok(None) => {}
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {}
            }
            self.folder_picker = None;
        }
    }

    fn start_relocation_plan(&mut self) {
        if self.scan_receiver.is_some() {
            self.relocation_message =
                "Finish or cancel the folder scan before planning a move.".to_owned();
            return;
        }
        if self.relocation_source.trim().is_empty() || self.relocation_parent.trim().is_empty() {
            self.relocation_message =
                "Select a source folder and a destination parent folder.".to_owned();
            return;
        }
        let source = PathBuf::from(self.relocation_source.trim());
        let destination_parent = PathBuf::from(self.relocation_parent.trim());
        let junction = self.relocation_junction;
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        std::thread::spawn(move || {
            let plan = relocation::plan_move(
                source,
                destination_parent,
                junction,
                &worker_cancel,
                &sender,
            )
            .map_err(|error| error.to_string());
            let _ = sender.send(RelocationEvent::Planned(plan));
        });
        self.relocation_receiver = Some(receiver);
        self.relocation_cancel = Some(cancel);
        self.relocation_plan = None;
        self.relocation_progress = "Checking paths and measuring files…".to_owned();
        self.relocation_message.clear();
    }

    fn start_relocation(&mut self, plan: MovePlan) {
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        std::thread::spawn(move || relocation::execute_move(plan, worker_cancel, sender));
        self.relocation_receiver = Some(receiver);
        self.relocation_cancel = Some(cancel);
        self.relocation_progress = "Copying and verifying files…".to_owned();
        self.relocation_message.clear();
        self.confirm_move = false;
    }

    fn poll_relocation(&mut self) {
        let mut finished = false;
        let mut succeeded = false;
        let mut planned = false;
        let mut logged: Option<Entry> = None;
        if let Some(receiver) = &self.relocation_receiver {
            loop {
                match receiver.try_recv() {
                    Ok(RelocationEvent::PlanningProgress { files, bytes }) => {
                        self.relocation_progress = format!(
                            "Planning: {files} files, {} measured",
                            storage::format_bytes(bytes)
                        );
                    }
                    Ok(RelocationEvent::Planned(Ok(plan))) => {
                        self.relocation_plan = Some(plan);
                        self.relocation_tone = Tone::Info;
                        self.relocation_progress.clear();
                        planned = true;
                        finished = true;
                        break;
                    }
                    Ok(RelocationEvent::Planned(Err(error))) => {
                        self.relocation_message = error;
                        self.relocation_tone = Tone::Danger;
                        self.relocation_progress.clear();
                        finished = true;
                        break;
                    }
                    Ok(RelocationEvent::Progress {
                        phase,
                        files,
                        bytes,
                        total_files,
                        total_bytes,
                    }) => {
                        self.relocation_progress = match phase {
                            MovePhase::Copying => format!(
                                "Copying and verifying: {files}/{total_files} files, {} of {}",
                                storage::format_bytes(bytes),
                                storage::format_bytes(total_bytes)
                            ),
                            MovePhase::Linking => {
                                "Creating the junction at the original path…".to_owned()
                            }
                            MovePhase::RemovingSource => format!(
                                "Removing verified source copies: {files}/{total_files} files"
                            ),
                        };
                    }
                    Ok(RelocationEvent::Finished(Ok(message))) => {
                        let mut entry = Entry::new(Action::Move, Status::Success, message.clone());
                        if let Some(plan) = self.relocation_plan.as_ref() {
                            entry.path = plan.source.to_string_lossy().into_owned();
                            entry.target = plan.destination.to_string_lossy().into_owned();
                            entry.bytes = plan.bytes;
                            entry.files = plan.files;
                        }
                        logged = Some(entry);
                        self.relocation_message = message;
                        self.relocation_tone = Tone::Success;
                        self.relocation_progress.clear();
                        succeeded = true;
                        finished = true;
                        break;
                    }
                    Ok(RelocationEvent::Finished(Err(error))) => {
                        let cancelled = error.to_lowercase().contains("cancel");
                        let mut entry = Entry::new(
                            Action::Move,
                            if cancelled {
                                Status::Cancelled
                            } else {
                                Status::Failed
                            },
                            error.clone(),
                        );
                        if let Some(plan) = self.relocation_plan.as_ref() {
                            entry.path = plan.source.to_string_lossy().into_owned();
                            entry.target = plan.destination.to_string_lossy().into_owned();
                            entry.bytes = plan.bytes;
                            entry.files = plan.files;
                        }
                        logged = Some(entry);
                        self.relocation_message = error;
                        self.relocation_tone = if cancelled {
                            Tone::Warning
                        } else {
                            Tone::Danger
                        };
                        self.relocation_progress.clear();
                        finished = true;
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.relocation_message =
                            "The relocation task stopped unexpectedly.".to_owned();
                        self.relocation_tone = Tone::Danger;
                        self.relocation_progress.clear();
                        finished = true;
                        break;
                    }
                }
            }
        }
        if finished {
            self.relocation_receiver = None;
            self.relocation_cancel = None;
            if succeeded {
                self.relocation_plan = None;
                self.refresh_drives();
            } else if !planned {
                self.relocation_plan = None;
            }
        }
        if let Some(entry) = logged {
            self.log(entry);
        }
        if let Some(receiver) = &self.relocation_picker {
            match receiver.try_recv() {
                Ok((RelocationPath::Source, Some(path))) => {
                    self.relocation_source = path.to_string_lossy().into_owned();
                }
                Ok((RelocationPath::Destination, Some(path))) => {
                    self.relocation_parent = path.to_string_lossy().into_owned();
                }
                Ok((RelocationPath::Junction, Some(path))) => {
                    self.junction_path = path.to_string_lossy().into_owned();
                    self.junction_info = None;
                    self.junction_message.clear();
                }
                Ok((RelocationPath::RuleSource, Some(path))) => {
                    self.rule_source = path.to_string_lossy().into_owned();
                }
                Ok((RelocationPath::RuleDestination, Some(path))) => {
                    self.rule_destination = path.to_string_lossy().into_owned();
                }
                Ok((_, None)) => {}
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {}
            }
            self.relocation_picker = None;
        }
    }

    fn choose_relocation_folder(&mut self, kind: RelocationPath) {
        if self.relocation_picker.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.relocation_picker = Some(receiver);
        std::thread::spawn(move || {
            let selected = rfd::FileDialog::new().pick_folder();
            let _ = sender.send((kind, selected));
        });
    }

    fn relocation(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        components::Header::new("Smart Relocation")
            .icon(Icon::Move)
            .description(
                "Move a folder by copying and verifying its contents before removing the source.",
            )
            .show(ui, &palette, |_ui| {});
        components::caption(
            ui,
            &palette,
            "System, application, and app-data folders are blocked. Links inside the source are \
             never followed or moved.",
        );
        ui.add_space(tokens::space::SM);
        if components::path_field(
            ui,
            &palette,
            "Source",
            &mut self.relocation_source,
            "Choose a folder",
            Some("Browse…"),
        ) {
            self.choose_relocation_folder(RelocationPath::Source);
        }
        if components::path_field(
            ui,
            &palette,
            "Destination parent",
            &mut self.relocation_parent,
            "Choose an existing folder on another drive",
            Some("Browse…"),
        ) {
            self.choose_relocation_folder(RelocationPath::Destination);
        }
        if self.relocation_receiver.is_none() {
            let junction = self.relocation_junction;
            let modes = [false, true];
            let labels = ["Move only", "Move + junction"];
            let mode_index = usize::from(self.relocation_junction);
            let mut mode_choice = None;
            components::form_row(ui, &palette, "Mode", |ui| {
                mode_choice = components::segmented(ui, &palette, &labels, mode_index);
            });
            if let Some(index) = mode_choice {
                self.relocation_junction = modes[index];
            }
            if junction != self.relocation_junction {
                self.relocation_plan = None;
                self.confirm_move = false;
                self.relocation_message.clear();
            }
            components::caption(
                ui,
                &palette,
                if self.relocation_junction {
                    "After the verified copy, the original path becomes an NTFS junction so applications keep finding their data. Needs NTFS or ReFS on both drives and a fixed destination drive."
                } else {
                    "The original folder path is removed once every file is verified at the destination."
                },
            );
        }
        ui.add_space(tokens::space::SM);
        ui.horizontal(|ui| {
            if self.relocation_receiver.is_none() {
                if components::primary_button(ui, &palette, "Build relocation plan").clicked() {
                    self.start_relocation_plan();
                }
            } else if components::secondary_button(ui, &palette, "Cancel task").clicked() {
                if let Some(cancel) = &self.relocation_cancel {
                    cancel.store(true, Ordering::Relaxed);
                }
            }
        });
        if !self.relocation_progress.is_empty() {
            let progress = self.relocation_progress.clone();
            components::progress_line(ui, &palette, &progress);
        }
        if !self.relocation_message.is_empty() {
            let message = self.relocation_message.clone();
            components::banner(ui, &palette, self.relocation_tone, message);
        }
        if let Some(plan) = self.relocation_plan.clone() {
            ui.add_space(tokens::space::MD);
            components::card(ui, &palette, false, |ui| {
                components::section_title(ui, &palette, "Review plan");
                ui.horizontal(|ui| {
                    components::status_badge(
                        ui,
                        &palette,
                        if plan.junction {
                            Tone::Info
                        } else {
                            Tone::Neutral
                        },
                        if plan.junction {
                            "Move + Junction"
                        } else {
                            "Move only"
                        },
                    );
                });
                ui.label(format!("Source: {}", plan.source.display()));
                ui.label(format!("Destination: {}", plan.destination.display()));
                ui.label(format!(
                    "{} across {} files and {} folders",
                    storage::format_bytes(plan.bytes),
                    plan.files,
                    plan.directories
                ));
                ui.label(format!(
                    "Estimated free space afterward: {} (includes a 100 MB safety reserve)",
                    storage::format_bytes(plan.destination_free_after)
                ));
                if plan.junction {
                    components::banner(
                        ui,
                        &palette,
                        Tone::Warning,
                        format!(
                            "The junction will be created at {} and points to {}.",
                            plan.source.display(),
                            plan.destination.display()
                        ),
                    );
                }
                if components::primary_button(ui, &palette, "Review and confirm move…").clicked()
                {
                    self.confirm_move = true;
                }
            });
            if self.confirm_move {
                let lines = if plan.junction {
                    [
                        "DiskPilot will copy the files without overwriting, verify each copied file with SHA-256, then remove the source files.",
                        "The source folder is renamed aside before the junction is created, so a failed junction restores the original path with nothing deleted.",
                        "Applications keep finding the data through the original path. If the destination drive letter changes, they lose access until the junction is recreated.",
                        "Files and folders inherit permissions from the destination folder; custom source ACLs are not preserved.",
                    ]
                } else {
                    [
                        "DiskPilot will copy the files without overwriting, verify each copied file with SHA-256, then remove the source files.",
                        "If copying fails or is cancelled, the source stays in place. A partial destination may remain for inspection.",
                        "Files and folders inherit permissions from the destination folder; custom source ACLs are not preserved.",
                        "",
                    ]
                };
                let plan = plan.clone();
                match components::confirm_dialog(
                    ui,
                    &palette,
                    "Confirm folder move",
                    Tone::Danger,
                    &lines,
                    "Confirm move",
                    "Cancel",
                ) {
                    Confirm::Confirmed => self.start_relocation(plan),
                    Confirm::Cancelled => self.confirm_move = false,
                    Confirm::Pending => {}
                }
            }
        }
        self.junction_tools(ui);
    }

    fn junction_tools(&mut self, ui: &mut egui::Ui) {
        ui.add_space(16.0);
        egui::CollapsingHeader::new(
            egui::RichText::new("Junction tools").size(tokens::type_scale::CARD_TITLE),
        )
        .show(ui, |ui| {
            let palette = self.palette;
            components::caption(
                ui,
                &palette,
                "Inspect a path and remove only the junction link. The folder it points to is \
                 never deleted.",
            );
            if components::path_field(
                ui,
                &palette,
                "Link path",
                &mut self.junction_path,
                "C:\\Users\\you\\Downloads",
                Some("Browse…"),
            ) {
                self.choose_relocation_folder(RelocationPath::Junction);
            }
            let busy = self.junction_check.is_some() || self.junction_removal.is_some();
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!busy && !self.junction_path.trim().is_empty(), |ui| {
                    if components::secondary_button(ui, &palette, "Inspect").clicked() {
                        self.start_junction_check();
                    }
                });
                if busy {
                    ui.spinner();
                }
            });
            if !self.junction_message.is_empty() {
                let message = self.junction_message.clone();
                components::banner(ui, &palette, self.junction_tone, message);
            }
            if let Some((path, kind)) = self.junction_info.clone() {
                match kind {
                    LinkKind::Junction { target } => {
                        components::card(ui, &palette, false, |ui| {
                            ui.horizontal(|ui| {
                                crate::ui::icons::draw(
                                    ui,
                                    Icon::Junction,
                                    tokens::layout::ICON,
                                    palette.accent,
                                );
                                ui.label(format!(
                                    "{} is a junction to {}.",
                                    path.display(),
                                    target.display(),
                                ));
                            });
                            ui.add_enabled_ui(!busy, |ui| {
                                if components::secondary_button(ui, &palette, "Remove junction…")
                                    .clicked()
                                {
                                    self.confirm_junction_removal = true;
                                }
                            });
                        });
                        if self.confirm_junction_removal {
                            let link_line = format!(
                                "DiskPilot will remove only the link at {}.",
                                path.display()
                            );
                            let data_line = format!(
                                "The data at {} stays in place; only the shortcut goes away.",
                                target.display()
                            );
                            let lines = [link_line.as_str(), data_line.as_str()];
                            let path = path.clone();
                            match components::confirm_dialog(
                                ui,
                                &palette,
                                "Remove junction",
                                Tone::Warning,
                                &lines,
                                "Remove junction",
                                "Keep junction",
                            ) {
                                Confirm::Confirmed => self.start_junction_removal(path),
                                Confirm::Cancelled => self.confirm_junction_removal = false,
                                Confirm::Pending => {}
                            }
                        }
                    }
                    LinkKind::OtherReparse { tag } => {
                        components::banner(
                            ui,
                            &palette,
                            Tone::Warning,
                            format!(
                                "{} is a reparse point using tag 0x{tag:X}, not an NTFS junction. \
                                 DiskPilot will not change it.",
                                path.display()
                            ),
                        );
                    }
                    LinkKind::Plain => {
                        components::caption(
                            ui,
                            &palette,
                            format!("{} is a normal folder, not a junction.", path.display()),
                        );
                    }
                }
            }
        });
    }

    fn start_junction_check(&mut self) {
        if self.junction_check.is_some() {
            return;
        }
        let path = PathBuf::from(self.junction_path.trim());
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let kind = junction::classify(&path).map_err(|error| error.to_string());
            let _ = sender.send((path, kind));
        });
        self.junction_check = Some(receiver);
        self.junction_info = None;
        self.confirm_junction_removal = false;
        self.junction_message = "Inspecting the folder…".to_owned();
    }

    fn start_junction_removal(&mut self, path: PathBuf) {
        if self.junction_removal.is_some() {
            return;
        }
        let expected = path.clone();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let result =
                junction::remove_directory_junction(&path).map_err(|error| error.to_string());
            let _ = sender.send((expected, result));
        });
        self.junction_removal = Some(receiver);
        self.confirm_junction_removal = false;
        self.junction_message = "Removing the junction…".to_owned();
    }

    fn poll_junction(&mut self) {
        let check = self.junction_check.as_ref().map(Receiver::try_recv);
        match check {
            Some(Ok((path, Ok(kind)))) => {
                if PathBuf::from(self.junction_path.trim()) == path {
                    self.junction_info = Some((path.clone(), kind));
                    self.junction_message = format!("Inspected {}.", path.display());
                    self.junction_tone = Tone::Info;
                } else {
                    self.junction_message.clear();
                }
                self.junction_check = None;
            }
            Some(Ok((_, Err(error)))) => {
                self.junction_message = error;
                self.junction_tone = Tone::Danger;
                self.junction_check = None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.junction_message = "The junction check stopped unexpectedly.".to_owned();
                self.junction_tone = Tone::Danger;
                self.junction_check = None;
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let removal = self.junction_removal.as_ref().map(Receiver::try_recv);
        match removal {
            Some(Ok((_, Ok(removal)))) => {
                self.junction_message = if removal.target_present {
                    format!(
                        "Junction removed from {}. Everything at {} is untouched.",
                        removal.link.display(),
                        removal.target.display()
                    )
                } else {
                    format!(
                        "Junction removed from {}. The target {} is not reachable now, so check that drive before moving data back.",
                        removal.link.display(),
                        removal.target.display()
                    )
                };
                self.log(Entry {
                    path: removal.link.to_string_lossy().into_owned(),
                    target: removal.target.to_string_lossy().into_owned(),
                    ..Entry::new(
                        Action::JunctionRemove,
                        if removal.target_present {
                            Status::Success
                        } else {
                            Status::Partial
                        },
                        self.junction_message.clone(),
                    )
                });
                self.junction_info = None;
                self.junction_removal = None;
            }
            Some(Ok((_, Err(error)))) => {
                self.log(Entry::new(
                    Action::JunctionRemove,
                    Status::Failed,
                    error.clone(),
                ));
                self.junction_message = error;
                self.junction_removal = None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.junction_message = "The junction removal stopped unexpectedly.".to_owned();
                self.junction_removal = None;
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    fn start_cleanup_scan(&mut self) {
        if self.cleanup_scan.is_some() {
            return;
        }
        let root = match cleanup::temp_root() {
            Ok(root) => root,
            Err(error) => {
                self.cleanup_message = format!("Windows did not report a temp folder: {error}");
                self.cleanup_tone = Tone::Danger;
                return;
            }
        };
        let days = self.config.cleanup.min_age_days;
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(cleanup::scan(&root, days, &worker_cancel));
        });
        self.cleanup_scan = Some(receiver);
        self.cleanup_scan_cancel = Some(cancel);
        self.cleanup_summary = None;
        self.cleanup_selected.clear();
        self.cleanup_message = "Listing disposable files…".to_owned();
        self.cleanup_tone = Tone::Info;
    }

    fn start_cleanup_run(&mut self) {
        if self.cleanup_run.is_some() || self.cleanup_selected.is_empty() {
            return;
        }
        let Some(summary) = self.cleanup_summary.clone() else {
            return;
        };
        let paths = self.cleanup_selected.clone();
        let root = summary.root.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let requested = paths.len();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(cleanup::recycle(&paths, &root, &worker_cancel));
        });
        self.cleanup_run = Some(receiver);
        self.cleanup_run_cancel = Some(cancel);
        self.confirm_cleanup = false;
        self.cleanup_message = format!("Sending {requested} files to the Recycle Bin…");
        self.cleanup_tone = Tone::Info;
    }

    fn poll_cleanup(&mut self) {
        let scan = self.cleanup_scan.as_ref().map(Receiver::try_recv);
        match scan {
            Some(Ok(Ok(summary))) => {
                let count = summary.candidates.len();
                self.cleanup_message = if count == 0 {
                    "Nothing disposable was found.".to_owned()
                } else {
                    format!(
                        "{count} files can be recycled, freeing {}.",
                        storage::format_bytes(summary.bytes_total)
                    )
                };
                self.cleanup_tone = if count == 0 {
                    Tone::Neutral
                } else {
                    Tone::Info
                };
                self.cleanup_summary = Some(summary);
                self.cleanup_selected.clear();
                self.cleanup_scan = None;
                self.cleanup_scan_cancel = None;
            }
            Some(Ok(Err(reason))) => {
                self.cleanup_message = reason;
                self.cleanup_tone = Tone::Danger;
                self.cleanup_scan = None;
                self.cleanup_scan_cancel = None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.cleanup_message = "The cleanup scan stopped unexpectedly.".to_owned();
                self.cleanup_tone = Tone::Danger;
                self.cleanup_scan = None;
                self.cleanup_scan_cancel = None;
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let run = match self.cleanup_run.as_ref() {
            Some(receiver) => match receiver.try_recv() {
                Ok(outcome) => Some(outcome),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    self.cleanup_message = "The recycle operation stopped unexpectedly.".to_owned();
                    self.cleanup_tone = Tone::Danger;
                    self.cleanup_run = None;
                    self.cleanup_run_cancel = None;
                    None
                }
            },
            None => None,
        };
        if let Some(outcome) = run {
            let failures = outcome.failures.len();
            self.cleanup_message = if outcome.cancelled {
                format!(
                    "Cancelled. {} files were already sent to the Recycle Bin.",
                    outcome.recycled.len()
                )
            } else if failures == 0 {
                format!(
                    "{} files moved to the Recycle Bin ({}). Restore them from there if needed.",
                    outcome.recycled.len(),
                    storage::format_bytes(outcome.recycled_bytes)
                )
            } else {
                format!(
                    "{} files moved to the Recycle Bin; {} could not be removed.",
                    outcome.recycled.len(),
                    failures
                )
            };
            self.cleanup_tone = if failures > 0 || outcome.cancelled {
                Tone::Warning
            } else {
                Tone::Success
            };
            self.log(Entry {
                path: self
                    .cleanup_summary
                    .as_ref()
                    .map(|summary| summary.root.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                bytes: outcome.recycled_bytes,
                files: outcome.recycled.len() as u64,
                ..Entry::new(
                    Action::Cleanup,
                    if failures > 0 || outcome.cancelled {
                        Status::Partial
                    } else {
                        Status::Success
                    },
                    self.cleanup_message.clone(),
                )
            });
            if !outcome.recycled.is_empty() {
                self.refresh_drives();
            }
            if let Some(summary) = self.cleanup_summary.as_mut() {
                summary
                    .candidates
                    .retain(|candidate| !outcome.recycled.contains(&candidate.path));
                summary.bytes_total = summary.candidates.iter().fold(0u64, |total, candidate| {
                    total.saturating_add(candidate.bytes)
                });
            }
            self.cleanup_selected.clear();
            self.cleanup_run = None;
            self.cleanup_run_cancel = None;
        }
    }

    fn commit_config(&mut self) -> io::Result<()> {
        self.config = self.config.clone().normalized();
        self.config.save()
    }

    fn log(&mut self, entry: Entry) {
        self.activity.push(entry);
        let start = self.activity.len().saturating_sub(activity::MAX_ENTRIES);
        if start > 0 {
            self.activity.drain(..start);
        }
        match activity::save(&self.activity) {
            Ok(()) => self.activity_error.clear(),
            Err(error) => {
                self.activity_error = format!("Operation history could not be saved: {error}");
                tracing::warn!(%error, "Activity history save failed");
            }
        }
    }

    fn apply_automation_settings(&mut self) {
        if let Err(error) = self.commit_config() {
            self.automation_message = format!("Could not save automation settings: {error}");
            tracing::error!(%error, "Automation settings save failed");
            return;
        }
        self.automation_watcher = None;
        self.automation_events = None;
        if !self.config.automation.monitor_enabled {
            return;
        }
        let minutes = u64::from(self.config.automation.check_interval_minutes);
        let (sender, receiver) = mpsc::channel();
        self.automation_watcher = Some(automation::start(
            automation::WatchPlan::from_config(&self.config),
            Duration::from_secs(minutes * 60),
            sender,
        ));
        self.automation_events = Some(receiver);
    }

    fn start_automation_check(&mut self) {
        if self.automation_check.is_some() {
            return;
        }
        let plan = automation::WatchPlan::from_config(&self.config);
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(automation::run_once(&plan));
        });
        self.automation_check = Some(receiver);
        self.automation_message = "Checking free space…".to_owned();
    }

    fn poll_automation(&mut self) {
        let manual = take_report(&mut self.automation_check);
        if let Some(result) = manual {
            self.record_report(result, false);
        }
        let watched = take_report(&mut self.automation_events);
        if let Some(result) = watched {
            self.record_report(result, true);
        }
    }

    fn record_report(&mut self, result: Result<Report, String>, periodic: bool) {
        let report = match result {
            Ok(report) => report,
            Err(message) => {
                self.automation_message = message;
                return;
            }
        };
        let signature = report.alert_signature();
        if signature != self.last_alert_signature {
            self.last_alert_signature = signature.clone();
            if signature.is_empty() {
                if !periodic {
                    self.automation_message =
                        "All watched drives are above the thresholds.".to_owned();
                }
            } else {
                self.log(Entry::new(
                    Action::Automation,
                    Status::Info,
                    format!(
                        "Free space dropped below the configured level: {signature}. Suggestions were prepared, nothing was moved."
                    ),
                ));
            }
        } else if !periodic {
            self.automation_message = if report.drives.is_empty() {
                "Add a rule to choose which drives to watch.".to_owned()
            } else {
                format!("Checked {} watched drive(s).", report.drives.len())
            };
        }
        self.automation_report = Some(report);
    }

    fn prepare_candidate(&mut self, candidate: &automation::Candidate) {
        let parent = candidate
            .destination
            .parent()
            .map(|parent| parent.to_path_buf())
            .unwrap_or_else(|| candidate.destination.clone());
        self.relocation_source = candidate.source.to_string_lossy().into_owned();
        self.relocation_parent = parent.to_string_lossy().into_owned();
        self.relocation_junction = candidate.junction;
        self.relocation_plan = None;
        self.confirm_move = false;
        self.relocation_message =
            "Folder pair loaded from the automation rule. Build the plan, then confirm the move."
                .to_owned();
        self.page = Page::Relocation;
    }

    fn save_rule(&mut self) {
        let source = PathBuf::from(self.rule_source.trim());
        let destination = PathBuf::from(self.rule_destination.trim());
        if source.as_os_str().is_empty() || destination.as_os_str().is_empty() {
            self.automation_message =
                "Choose both a source folder and a destination folder.".to_owned();
            return;
        }
        if !source.is_dir() {
            self.automation_message = format!("{} is not an existing folder.", source.display());
            return;
        }
        if !destination.is_dir() {
            self.automation_message = format!(
                "{} is not an existing folder. Choose a destination that already exists.",
                destination.display()
            );
            return;
        }
        if let Some(index) = self.editing_rule {
            let Some(rule) = self.config.automation.rules.get_mut(index) else {
                self.editing_rule = None;
                return;
            };
            rule.name = self.rule_name.trim().to_owned();
            rule.source = source;
            rule.destination = destination;
            rule.junction = self.rule_junction;
        } else {
            if self
                .config
                .automation
                .rules
                .iter()
                .any(|rule| rule.source == source)
            {
                self.automation_message =
                    "That source folder already has a rule. Edit the existing rule instead."
                        .to_owned();
                return;
            }
            self.config
                .automation
                .rules
                .push(crate::config::RelocationRule {
                    name: self.rule_name.trim().to_owned(),
                    source,
                    destination,
                    junction: self.rule_junction,
                    enabled: true,
                });
        }
        self.clear_rule_form();
        self.apply_automation_settings();
    }

    fn clear_rule_form(&mut self) {
        self.rule_name.clear();
        self.rule_source.clear();
        self.rule_destination.clear();
        self.rule_junction = false;
        self.editing_rule = None;
    }

    fn edit_rule(&mut self, index: usize) {
        let Some(rule) = self.config.automation.rules.get(index).cloned() else {
            return;
        };
        self.rule_name = rule.name;
        self.rule_source = rule.source.to_string_lossy().into_owned();
        self.rule_destination = rule.destination.to_string_lossy().into_owned();
        self.rule_junction = rule.junction;
        self.editing_rule = Some(index);
    }

    fn remove_rule(&mut self, index: usize) {
        if index >= self.config.automation.rules.len() {
            self.confirm_rule_remove = None;
            return;
        }
        let rule = self.config.automation.rules.remove(index);
        self.confirm_rule_remove = None;
        if self.editing_rule == Some(index) {
            self.clear_rule_form();
        } else if let Some(previous) = self.editing_rule {
            self.editing_rule = if previous > index {
                Some(previous - 1)
            } else {
                None
            };
        }
        self.automation_message = format!(
            "Rule {} was removed. DiskPilot will no longer suggest it.",
            if rule.name.trim().is_empty() {
                rule.source.to_string_lossy().into_owned()
            } else {
                rule.name.clone()
            }
        );
        self.apply_automation_settings();
    }

    fn automation_page(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        components::Header::new("Automation")
            .icon(Icon::Automation)
            .description(
                "DiskPilot watches the free space of the drives your rules read from and suggests \
                 moves. Nothing is copied, deleted, or linked without a plan you confirm.",
            )
            .show(ui, &palette, |_ui| {});
        components::card(ui, &palette, false, |ui| {
            components::section_title(ui, &palette, "Watching");
            let was_enabled = self.config.automation.monitor_enabled;
            let mut restart = false;
            ui.horizontal(|ui| {
                if ui
                    .checkbox(
                        &mut self.config.automation.monitor_enabled,
                        "Check free space automatically",
                    )
                    .changed()
                {
                    restart = true;
                }
                components::caption(
                    ui,
                    &palette,
                    if self.config.automation.monitor_enabled {
                        "Runs on a background worker that only reads volume capacity."
                    } else {
                        "Use Check now to evaluate the rules on demand."
                    },
                );
            });
            ui.add_space(tokens::space::SM);
            let interval = components::form_row(ui, &palette, "Check every", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.config.automation.check_interval_minutes, 1..=720)
                        .suffix(" min"),
                )
            });
            restart |= interval.drag_stopped();
            let warning = components::form_row(ui, &palette, "Suggest below", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.config.automation.warning_free_gb, 1..=512)
                        .suffix(" GB"),
                )
            });
            let critical = components::form_row(ui, &palette, "Critical below", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.config.automation.critical_free_gb, 1..=512)
                        .suffix(" GB"),
                )
            });
            components::caption(
                ui,
                &palette,
                format!(
                    "Thresholds apply to the free space of a watched drive; the destination must keep {} free.",
                    storage::format_bytes(
                        self.config.automation.destination_reserve_gb * 1024 * 1024 * 1024
                    )
                ),
            );
            let reserve = components::form_row(ui, &palette, "Destination reserve", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.config.automation.destination_reserve_gb, 1..=512)
                        .suffix(" GB"),
                )
            });
            restart |= warning.drag_stopped() || critical.drag_stopped() || reserve.drag_stopped();
            if self.config.automation.critical_free_gb > self.config.automation.warning_free_gb {
                self.config.automation.critical_free_gb = self.config.automation.warning_free_gb;
                restart = true;
            }
            ui.horizontal(|ui| {
                if components::primary_button(ui, &palette, "Check now").clicked() {
                    self.start_automation_check();
                }
                if self.automation_check.is_some() {
                    ui.spinner();
                }
                if restart {
                    if was_enabled != self.config.automation.monitor_enabled {
                        self.log(Entry::new(
                            Action::Automation,
                            Status::Info,
                            if self.config.automation.monitor_enabled {
                                "Automatic free-space watching enabled by the user."
                            } else {
                                "Automatic free-space watching disabled by the user."
                            },
                        ));
                    }
                    self.apply_automation_settings();
                }
            });
            if self.config.automation.monitor_enabled {
                components::caption(
                    ui,
                    &palette,
                    format!(
                        "Watching every {} minute(s). Suggestions only; a move still needs your confirmation.",
                        self.config.automation.check_interval_minutes
                    ),
                );
            }
            if !self.automation_message.is_empty() {
                let message = self.automation_message.clone();
                let tone = if message.starts_with("Could not") || message.contains("failed") {
                    Tone::Danger
                } else {
                    Tone::Info
                };
                components::banner(ui, &palette, tone, message);
            }
        });

        ui.add_space(tokens::space::MD);
        components::card(ui, &palette, false, |ui| {
            components::section_title(ui, &palette, "Managed folders");
            if self.config.automation.rules.is_empty() {
                components::empty_state(
                    ui,
                    &palette,
                    Icon::Folder,
                    "No folders are managed yet",
                    "DiskPilot never suggests anything outside this list.",
                );
            }
            for (index, rule) in self.config.automation.rules.clone().iter().enumerate() {
                ui.horizontal(|ui| {
                    let mut enabled = rule.enabled;
                    if ui
                        .checkbox(&mut enabled, "")
                        .on_hover_text("Include this rule in capacity checks")
                        .changed()
                    {
                        if let Some(rule) = self.config.automation.rules.get_mut(index) {
                            rule.enabled = enabled;
                        }
                        self.apply_automation_settings();
                    }
                    ui.label(egui::RichText::new(if rule.name.trim().is_empty() {
                        rule.source
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                    } else {
                        rule.name.as_str().into()
                    }));
                    components::caption(
                        ui,
                        &palette,
                        format!(
                            "{} → {}{}",
                            rule.source.display(),
                            rule.destination.display(),
                            if rule.junction { " (junction)" } else { "" }
                        ),
                    );
                    if !rule.enabled {
                        components::status_badge(ui, &palette, Tone::Neutral, "paused");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if components::secondary_button(ui, &palette, "Remove").clicked() {
                            self.confirm_rule_remove = Some(index);
                        }
                        if components::secondary_button(ui, &palette, "Edit").clicked() {
                            self.edit_rule(index);
                        }
                    });
                });
                if self.confirm_rule_remove == Some(index) {
                    match components::confirm_dialog(
                        ui,
                        &palette,
                        "Remove rule",
                        Tone::Warning,
                        &["Removing a rule only stops future suggestions. No files change."],
                        "Remove rule",
                        "Keep rule",
                    ) {
                        Confirm::Confirmed => self.remove_rule(index),
                        Confirm::Cancelled => self.confirm_rule_remove = None,
                        Confirm::Pending => {}
                    }
                }
            }
        });

        ui.add_space(12.0);
        components::card(ui, &palette, self.editing_rule.is_some(), |ui| {
            components::section_title(
                ui,
                &palette,
                if self.editing_rule.is_some() {
                    "Edit rule"
                } else {
                    "Add rule"
                },
            );
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Name").size(tokens::type_scale::BODY));
                ui.add(
                    egui::TextEdit::singleline(&mut self.rule_name)
                        .hint_text("Downloads")
                        .font(egui::FontId::proportional(tokens::type_scale::BODY))
                        .desired_width(ui.available_width() - tokens::space::XXXL),
                );
            });
            if components::path_field(
                ui,
                &palette,
                "Source",
                &mut self.rule_source,
                "Folder DiskPilot may suggest moving",
                Some("Browse…"),
            ) {
                self.choose_relocation_folder(RelocationPath::RuleSource);
            }
            if components::path_field(
                ui,
                &palette,
                "Destination",
                &mut self.rule_destination,
                "Existing folder on another drive",
                Some("Browse…"),
            ) {
                self.choose_relocation_folder(RelocationPath::RuleDestination);
            }
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut self.rule_junction,
                    egui::RichText::new("Leave a junction at the original path")
                        .size(tokens::type_scale::BODY),
                )
                .on_hover_text(
                    "Applications keep using the old path. Needs NTFS or ReFS on both drives and a \
                     fixed destination drive.",
                );
            });
            components::caption(
                ui,
                &palette,
                "A junction needs NTFS or ReFS on both drives and a fixed destination.",
            );
            ui.horizontal(|ui| {
                if components::primary_button(ui, &palette, "Save rule").clicked() {
                    self.save_rule();
                }
                if components::secondary_button(ui, &palette, "Clear form").clicked() {
                    self.clear_rule_form();
                }
            });
        });

        ui.add_space(tokens::space::MD);
        self.automation_suggestions(ui);
    }

    fn automation_suggestions(&mut self, ui: &mut egui::Ui) {
        let Some(report) = self.automation_report.clone() else {
            return;
        };
        let palette = self.palette;
        components::card(ui, &palette, false, |ui| {
            ui.horizontal(|ui| {
                components::section_title(ui, &palette, "Suggestions");
                ui.label(
                    egui::RichText::new(format!("Checked {}", format_modified(report.at)))
                        .small()
                        .weak(),
                );
                let alarming = report.alert_count();
                if alarming > 0 {
                    ui.colored_label(
                        egui::Color32::from_rgb(225, 165, 55),
                        format!("{alarming} drive(s) below the thresholds"),
                    );
                }
            });
            if report.drives.is_empty() {
                ui.label("No enabled rule points at an accessible drive yet.");
            }
            for drive in &report.drives {
                let tone = match drive.level {
                    Level::Critical => Tone::Danger,
                    Level::Warning => Tone::Warning,
                    Level::Healthy => Tone::Success,
                };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} {}", drive.root, drive.label))
                            .size(tokens::type_scale::BODY)
                            .color(tone.color(&palette)),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "{} free of {}",
                            storage::format_bytes(drive.free_bytes),
                            storage::format_bytes(drive.total_bytes)
                        ))
                        .size(tokens::type_scale::SECONDARY)
                        .color(palette.text_secondary),
                    );
                    components::status_badge(ui, &palette, tone, drive.level.label());
                });
            }
            if report.candidates.is_empty() && !report.blocked.is_empty() {
                components::empty_state(
                    ui,
                    &palette,
                    Icon::Move,
                    "Nothing can be suggested safely",
                    "Every rule is blocked for the reason listed below.",
                );
            }
            for candidate in &report.candidates {
                components::card(ui, &palette, false, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} → {}",
                                candidate.source.display(),
                                candidate.destination.display()
                            ))
                            .size(tokens::type_scale::BODY),
                        );
                        if candidate.junction {
                            ui.label(
                                egui::RichText::new("junction")
                                    .size(tokens::type_scale::SECONDARY)
                                    .color(palette.text_secondary),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if components::primary_button(ui, &palette, "Prepare move").clicked() {
                                let candidate = candidate.clone();
                                self.prepare_candidate(&candidate);
                            }
                        });
                    });
                    let tone = match candidate.drive_level {
                        Level::Critical => Tone::Danger,
                        Level::Warning => Tone::Warning,
                        Level::Healthy => Tone::Neutral,
                    };
                    components::status_badge(ui, &palette, tone, &candidate.note);
                });
            }
            if !report.blocked.is_empty() {
                ui.add_space(tokens::space::XS);
                components::caption(ui, &palette, "Rules that cannot run yet");
                for blocked in &report.blocked {
                    ui.label(
                        egui::RichText::new(format!("{}: {}", blocked.rule, blocked.reason))
                            .size(tokens::type_scale::SECONDARY)
                            .color(palette.text_secondary),
                    );
                }
            }
        });
    }

    fn activity_page(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        components::Header::new("Activity Log")
            .icon(Icon::Log)
            .description(
                "Operations that changed, or could have changed, your data are kept on this PC.",
            )
            .show(ui, &palette, |_ui| {});
        if !self.activity_error.is_empty() {
            let message = self.activity_error.clone();
            components::banner(ui, &palette, Tone::Warning, message);
            ui.add_space(tokens::space::SM);
        }
        let filters = [
            ActivityFilter::All,
            ActivityFilter::Moves,
            ActivityFilter::Scans,
            ActivityFilter::Junctions,
            ActivityFilter::Automation,
            ActivityFilter::Cleanups,
        ];
        let filter_labels = [
            "All",
            "Moves",
            "Scans",
            "Junctions",
            "Automation",
            "Cleanups",
        ];
        let filter_index = filters
            .iter()
            .position(|filter| *filter == self.activity_filter)
            .unwrap_or(0);
        let mut filter_choice = None;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Show")
                    .size(tokens::type_scale::SECONDARY)
                    .color(palette.text_secondary),
            );
            filter_choice = components::segmented(ui, &palette, &filter_labels, filter_index);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if components::secondary_button(ui, &palette, "Clear history…").clicked() {
                    self.confirm_clear_activity = true;
                }
            });
        });
        if let Some(index) = filter_choice {
            self.activity_filter = filters[index];
        }
        ui.add_space(tokens::space::SM);
        ui.horizontal(|ui| {
            crate::ui::icons::draw(
                ui,
                Icon::Search,
                tokens::layout::ICON_SMALL,
                palette.text_secondary,
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.activity_search)
                    .hint_text("Search path or message")
                    .margin(egui::Vec2::new(10.0, 8.0))
                    .font(egui::FontId::proportional(tokens::type_scale::BODY))
                    .desired_width(ui.available_width()),
            );
        });
        if self.confirm_clear_activity {
            match components::confirm_dialog(
                ui,
                &palette,
                "Clear operation history",
                Tone::Warning,
                &[
                    "This deletes the stored history of past operations.",
                    "Your files and folders are not changed.",
                ],
                "Clear history",
                "Keep history",
            ) {
                Confirm::Confirmed => {
                    self.activity.clear();
                    self.log(Entry::new(
                        Action::Automation,
                        Status::Info,
                        "Operation history cleared by the user.",
                    ));
                    self.confirm_clear_activity = false;
                }
                Confirm::Cancelled => self.confirm_clear_activity = false,
                Confirm::Pending => {}
            }
        }

        let search = self.activity_search.trim().to_lowercase();
        let filter = self.activity_filter;
        let mut visible: Vec<&Entry> = self
            .activity
            .iter()
            .rev()
            .filter(|entry| filter.matches(entry))
            .filter(|entry| {
                search.is_empty()
                    || entry.message.to_lowercase().contains(&search)
                    || entry.path.to_lowercase().contains(&search)
                    || entry.target.to_lowercase().contains(&search)
            })
            .collect();
        let total = visible.len();
        if visible.is_empty() {
            components::empty_state(
                ui,
                &palette,
                Icon::Log,
                "No matching operations",
                "Run a scan or a move, or widen the filter above.",
            );
            return;
        }
        visible.truncate(120);
        let columns = [
            components::Column::new("Time", 140.0),
            components::Column::new("Operation", 110.0),
            components::Column::new("Status", 100.0),
            components::Column::new("Detail", 0.0),
            components::Column::new("Size", 84.0).right(),
        ];
        let widths = components::table_widths(ui.available_width(), &columns);
        components::table_header(ui, &palette, &columns, &widths);
        for (index, entry) in visible.iter().enumerate() {
            let paths = if entry.target.is_empty() {
                entry.path.clone()
            } else {
                format!("{} → {}", entry.path, entry.target)
            };
            let detail_tip = if paths.is_empty() {
                entry.message.clone()
            } else {
                format!("{}\n{paths}", entry.message)
            };
            components::table_row(
                ui,
                &palette,
                &columns,
                &widths,
                index % 2 == 1,
                |column, ui| match column {
                    0 => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(activity::format_time(entry.at))
                                    .size(tokens::type_scale::SECONDARY)
                                    .color(palette.text_secondary),
                            )
                            .truncate(),
                        );
                    }
                    1 => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(entry.action.label())
                                    .size(tokens::type_scale::BODY)
                                    .color(palette.text_primary),
                            )
                            .truncate(),
                        );
                    }
                    2 => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(entry.status.label())
                                    .size(tokens::type_scale::SECONDARY)
                                    .color(Self::status_tone(entry.status).color(&palette)),
                            )
                            .truncate(),
                        );
                    }
                    3 => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(entry.message.clone())
                                    .size(tokens::type_scale::BODY)
                                    .color(palette.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&detail_tip);
                    }
                    _ => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(if entry.bytes > 0 {
                                    storage::format_bytes(entry.bytes)
                                } else {
                                    "—".to_owned()
                                })
                                .size(tokens::type_scale::SECONDARY)
                                .color(palette.text_secondary),
                            )
                            .truncate(),
                        );
                    }
                },
            );
        }
        if total > visible.len() {
            components::caption(
                ui,
                &palette,
                format!(
                    "Showing the newest {} of {total} matching entries.",
                    visible.len()
                ),
            );
        }
    }

    fn status_tone(status: Status) -> Tone {
        match status {
            Status::Success => Tone::Success,
            Status::Partial | Status::Cancelled => Tone::Warning,
            Status::Failed => Tone::Danger,
            Status::Info => Tone::Info,
        }
    }

    fn cleanup_page(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        components::Header::new("Safe Cleanup")
            .icon(Icon::Cleanup)
            .description(
                "DiskPilot only lists files it can show are disposable, and every removal goes \
                 to the Recycle Bin so you can undo it.",
            )
            .show(ui, &palette, |_ui| {});
        components::banner(
            ui,
            &palette,
            Tone::Info,
            "System files, Windows Update, WinSxS, installer data, the registry, and pagefiles \
             are never offered. Personal documents and app folders are never listed.",
        );
        ui.add_space(tokens::space::SM);

        let busy = self.cleanup_scan.is_some() || self.cleanup_run.is_some();
        let age = components::form_row(ui, &palette, "Only files untouched for", |ui| {
            ui.add(
                egui::Slider::new(&mut self.config.cleanup.min_age_days, 1..=365).suffix(" days"),
            )
            .drag_stopped()
        });
        if age {
            let _ = self.commit_config();
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!busy, |ui| {
                if components::primary_button(ui, &palette, "Scan temp folder").clicked() {
                    self.start_cleanup_scan();
                }
            });
            if self.cleanup_scan.is_some() {
                if let Some(cancel) = &self.cleanup_scan_cancel {
                    if components::secondary_button(ui, &palette, "Cancel scan").clicked() {
                        cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
            if busy {
                ui.spinner();
            }
        });
        if !self.cleanup_message.is_empty() {
            let message = self.cleanup_message.clone();
            components::banner(ui, &palette, self.cleanup_tone, message);
        }

        let Some(summary) = self.cleanup_summary.clone() else {
            if !busy {
                ui.add_space(tokens::space::SM);
                components::empty_state(
                    ui,
                    &palette,
                    Icon::Cleanup,
                    "No scan yet",
                    "Start a scan to list the disposable files in this user's temp folder.",
                );
            }
            return;
        };

        ui.add_space(tokens::space::SM);
        ui.horizontal(|ui| {
            ui.label(components::emphasis(
                format!(
                    "{} files, {}",
                    summary.candidates.len(),
                    storage::format_bytes(summary.bytes_total)
                ),
                tokens::type_scale::BODY,
                palette.text_primary,
            ));
            components::caption(
                ui,
                &palette,
                format!(
                    "scanned {} ago, older than {} days",
                    format_modified(summary.at),
                    summary.min_age_days
                ),
            );
            components::caption(ui, &palette, format!("in {}", summary.root.display()));
        });
        ui.horizontal(|ui| {
            components::caption(
                ui,
                &palette,
                format!(
                    "Skipped: {} newer, {} not temporary, {} links, {} unreadable",
                    summary.skipped.too_young,
                    summary.skipped.not_matching,
                    summary.skipped.links,
                    summary.skipped.unreadable
                ),
            );
        });
        for warning in &summary.warnings {
            components::banner(ui, &palette, Tone::Warning, warning.clone());
        }

        if summary.candidates.is_empty() {
            return;
        }
        ui.add_space(tokens::space::XS);
        ui.horizontal(|ui| {
            if components::secondary_button(ui, &palette, "Select all").clicked() {
                self.cleanup_selected = summary.candidates.iter().map(|c| c.path.clone()).collect();
            }
            if components::secondary_button(ui, &palette, "Select none").clicked() {
                self.cleanup_selected.clear();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{} selected", self.cleanup_selected.len()))
                        .size(tokens::type_scale::SECONDARY)
                        .color(palette.text_secondary),
                );
            });
        });

        let columns = [
            components::Column::new("", 28.0),
            components::Column::new("File", 0.0),
            components::Column::new("Modified", 150.0),
            components::Column::new("Size", 92.0).right(),
        ];
        let widths = components::table_widths(ui.available_width(), &columns);
        components::table_header(ui, &palette, &columns, &widths);
        for (index, candidate) in summary.candidates.iter().take(400).enumerate() {
            let mut checked = summary.is_selected(&candidate.path, &self.cleanup_selected);
            components::table_row(
                ui,
                &palette,
                &columns,
                &widths,
                index % 2 == 1,
                |column, ui| match column {
                    0 => {
                        if ui
                            .checkbox(&mut checked, "")
                            .on_hover_text("Include this file in the recycle list")
                            .changed()
                        {
                            if checked {
                                if !self.cleanup_selected.contains(&candidate.path) {
                                    self.cleanup_selected.push(candidate.path.clone());
                                }
                            } else {
                                self.cleanup_selected.retain(|path| path != &candidate.path);
                            }
                        }
                    }
                    1 => {
                        let name = candidate
                            .path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&name)
                                    .size(tokens::type_scale::BODY)
                                    .color(palette.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(candidate.path.display().to_string());
                    }
                    2 => {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(
                                    candidate
                                        .modified
                                        .map(format_modified)
                                        .unwrap_or_else(|| "unknown".to_owned()),
                                )
                                .size(tokens::type_scale::SECONDARY)
                                .color(palette.text_secondary),
                            )
                            .truncate(),
                        );
                    }
                    _ => {
                        ui.label(
                            egui::RichText::new(storage::format_bytes(candidate.bytes))
                                .size(tokens::type_scale::SECONDARY)
                                .color(palette.text_secondary),
                        );
                    }
                },
            );
        }
        if summary.candidates.len() > 400 {
            components::caption(
                ui,
                &palette,
                format!(
                    "Showing the first 400 of {}; Select all covers every listed file.",
                    summary.candidates.len()
                ),
            );
        }

        ui.add_space(tokens::space::SM);
        let selected_bytes = summary.selected_bytes(&self.cleanup_selected);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!busy && !self.cleanup_selected.is_empty(), |ui| {
                if components::primary_button(ui, &palette, "Recycle selected…").clicked() {
                    self.confirm_cleanup = true;
                }
            });
            ui.label(
                egui::RichText::new(format!(
                    "Frees about {} to the Recycle Bin",
                    storage::format_bytes(selected_bytes)
                ))
                .size(tokens::type_scale::SECONDARY)
                .color(palette.text_secondary),
            );
        });

        if self.confirm_cleanup {
            let count = self.cleanup_selected.len();
            let first_line = format!(
                "DiskPilot will move {count} files to the Recycle Bin ({})",
                storage::format_bytes(selected_bytes)
            );
            let lines = [
                first_line.as_str(),
                "They stay restorable from the Recycle Bin on that drive. If that drive has the Recycle Bin disabled, Windows frees the space immediately instead.",
            ];
            let summary_root = summary.root.clone();
            match components::confirm_dialog(
                ui,
                &palette,
                "Recycle selected files",
                Tone::Danger,
                &lines,
                "Move to Recycle Bin",
                "Cancel",
            ) {
                Confirm::Confirmed => {
                    let _ = summary_root;
                    self.start_cleanup_run();
                }
                Confirm::Cancelled => self.confirm_cleanup = false,
                Confirm::Pending => {}
            }
        }
    }

    fn analyzer(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        components::Header::new("Storage Analyzer")
            .icon(Icon::Analyzer)
            .description("Inspect file metadata without opening file contents.")
            .show(ui, &palette, |_ui| {});
        let scanning = self.scan_receiver.is_some();
        let modes = [ScanMode::Folder, ScanMode::Drive];
        let labels = ["Folder", "Drive"];
        let mode_index = modes
            .iter()
            .position(|mode| *mode == self.scan_mode)
            .unwrap_or(0);
        let mut mode_choice = None;
        components::form_row(ui, &palette, "Scan mode", |ui| {
            ui.add_enabled_ui(!scanning, |ui| {
                mode_choice = components::segmented(ui, &palette, &labels, mode_index);
            });
        });
        if let Some(index) = mode_choice {
            self.scan_mode = modes[index];
        }
        match self.scan_mode {
            ScanMode::Folder => {
                if components::path_field(
                    ui,
                    &palette,
                    "Folder",
                    &mut self.scan_path,
                    "Enter a folder path",
                    Some("Browse…"),
                ) && self.folder_picker.is_none()
                {
                    let (sender, receiver) = mpsc::channel();
                    self.folder_picker = Some(receiver);
                    std::thread::spawn(move || {
                        let selected = rfd::FileDialog::new().pick_folder();
                        let _ = sender.send(selected);
                    });
                }
            }
            ScanMode::Drive => {
                let selected = self
                    .selected_scan_drive()
                    .map(|drive| format!("{}  {}", drive.root, drive.label))
                    .unwrap_or_else(|| "No local drive available".to_owned());
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Partition").size(tokens::type_scale::BODY));
                    egui::ComboBox::from_id_salt("analyzer-drive")
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            for drive in self.drives.iter().filter(|drive| {
                                matches!(
                                    drive.drive_type.as_str(),
                                    "Fixed drive" | "Removable drive"
                                )
                            }) {
                                ui.selectable_value(
                                    &mut self.scan_drive,
                                    drive.root.clone(),
                                    format!("{}  {}", drive.root, drive.label),
                                );
                            }
                        });
                });
                components::caption(
                    ui,
                    &palette,
                    "Uses Windows directory traversal. Inaccessible entries and reparse points are skipped. Fast NTFS/MFT scanning is not implemented; this does not inspect every physical disk allocation.",
                );
            }
        }
        ui.horizontal(|ui| {
            if scanning {
                if components::secondary_button(ui, &palette, "Cancel scan").clicked() {
                    if let Some(cancel) = &self.scan_cancel {
                        cancel.store(true, Ordering::Relaxed);
                    }
                }
            } else if components::primary_button(
                ui,
                &palette,
                match self.scan_mode {
                    ScanMode::Folder => "Scan folder",
                    ScanMode::Drive => "Scan drive",
                },
            )
            .clicked()
            {
                self.start_scan();
            }
        });
        if !self.scan_error.is_empty() {
            let message = self.scan_error.clone();
            components::banner(ui, &palette, Tone::Danger, message);
        }
        if self.scan_receiver.is_some() {
            components::progress_line(
                ui,
                &palette,
                &format!(
                    "{} · {} · {} files, {} folders, {} discovered, {} inaccessible entries skipped",
                    self.last_scan_mode.label(),
                    self.scan_target.display(),
                    self.scan_progress.files,
                    self.scan_progress.directories,
                    storage::format_bytes(self.scan_progress.bytes),
                    self.scan_progress.inaccessible
                ),
            );
        }
        if !self.analyzer_message.is_empty() {
            components::banner(ui, &palette, Tone::Warning, self.analyzer_message.clone());
        }
        if self.scan_report.is_some() {
            ui.horizontal(|ui| {
                crate::ui::icons::draw(
                    ui,
                    Icon::Search,
                    tokens::layout::ICON_SMALL,
                    palette.text_secondary,
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.analyzer_search)
                        .hint_text("Filter current results by name or path")
                        .font(egui::FontId::proportional(tokens::type_scale::BODY))
                        .desired_width(ui.available_width()),
                );
                if !self.analyzer_search.is_empty()
                    && components::secondary_button(ui, &palette, "Clear").clicked()
                {
                    self.analyzer_search.clear();
                }
            });
        }
        let search = self.analyzer_search.trim().to_lowercase();
        if let Some(report) = self.scan_report.as_ref() {
            ui.add_space(tokens::space::MD);
            ui.horizontal(|ui| {
                ui.label(components::emphasis(
                    "Scan results",
                    tokens::type_scale::SECTION_TITLE,
                    palette.text_primary,
                ));
                if report.cancelled {
                    components::status_badge(ui, &palette, Tone::Warning, "Partial results");
                }
                components::status_badge(ui, &palette, Tone::Info, self.last_scan_mode.label());
            });
            ui.label(format!(
                "{} found across {} files and {} folders; {} inaccessible items skipped, {} links not followed.",
                storage::format_bytes(report.progress.bytes),
                report.progress.files,
                report.progress.directories,
                report.progress.inaccessible,
                report.progress.skipped_links
            ));
            components::caption(
                ui,
                &palette,
                format!("Scanned folder: {}", report.root.display()),
            );
            ui.add_space(tokens::space::SM);
            egui::CollapsingHeader::new(
                egui::RichText::new("Largest folders").size(tokens::type_scale::CARD_TITLE),
            )
            .default_open(true)
            .show(ui, |ui| {
                let matching_folders = report.folders.iter().any(|folder| {
                    search.is_empty() || folder.name.to_lowercase().contains(&search)
                });
                if !matching_folders {
                    components::caption(
                        ui,
                        &palette,
                        if report.folders.is_empty() {
                            "No child folders found."
                        } else {
                            "No folders match this filter."
                        },
                    );
                }
                let folder_columns = [
                    components::Column::new("Folder", 0.0),
                    components::Column::new("Size", 140.0).right(),
                ];
                let folder_widths = components::table_widths(ui.available_width(), &folder_columns);
                components::table_header(ui, &palette, &folder_columns, &folder_widths);
                for (index, folder) in report
                    .folders
                    .iter()
                    .filter(|folder| {
                        search.is_empty() || folder.name.to_lowercase().contains(&search)
                    })
                    .enumerate()
                {
                    components::table_row(
                        ui,
                        &palette,
                        &folder_columns,
                        &folder_widths,
                        index % 2 == 1,
                        |column, ui| {
                            let text = if column == 0 {
                                egui::RichText::new(&folder.name)
                                    .size(tokens::type_scale::BODY)
                                    .color(palette.text_primary)
                            } else {
                                egui::RichText::new(storage::format_bytes(folder.size))
                                    .size(tokens::type_scale::SECONDARY)
                                    .color(palette.text_secondary)
                            };
                            ui.add(egui::Label::new(text).truncate());
                        },
                    );
                }
            });
            egui::CollapsingHeader::new(
                egui::RichText::new("Largest files").size(tokens::type_scale::CARD_TITLE),
            )
            .default_open(true)
            .show(ui, |ui| {
                let sorts = [FileSort::Size, FileSort::Name, FileSort::Modified];
                let sort_labels = ["Size", "Name", "Modified"];
                let sort_index = sorts
                    .iter()
                    .position(|sort| *sort == self.file_sort)
                    .unwrap_or(0);
                let mut sort_choice = None;
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Sort by")
                            .size(tokens::type_scale::SECONDARY)
                            .color(palette.text_secondary),
                    );
                    sort_choice = components::segmented(ui, &palette, &sort_labels, sort_index);
                });
                if let Some(index) = sort_choice {
                    self.file_sort = sorts[index];
                }
                let mut files: Vec<_> = report
                    .largest_files
                    .iter()
                    .filter(|file| {
                        search.is_empty()
                            || file.path.to_string_lossy().to_lowercase().contains(&search)
                    })
                    .collect();
                match self.file_sort {
                    FileSort::Size => files.sort_by(|a, b| b.size.cmp(&a.size)),
                    FileSort::Name => files.sort_by(|a, b| a.path.cmp(&b.path)),
                    FileSort::Modified => files.sort_by(|a, b| b.modified.cmp(&a.modified)),
                }
                if files.is_empty() {
                    components::empty_state(
                        ui,
                        &palette,
                        Icon::Search,
                        "No files match this filter",
                        "Change the search text to review the largest files from this scan.",
                    );
                } else {
                    let columns = [
                        components::Column::new("File", 0.0),
                        components::Column::new("Last modified", 150.0),
                        components::Column::new("Size", 96.0).right(),
                        components::Column::new("Location", 88.0).right(),
                    ];
                    let widths = components::table_widths(ui.available_width(), &columns);
                    components::table_header(ui, &palette, &columns, &widths);
                    let mut reveal_error: Option<String> = None;
                    for (index, file) in files.iter().enumerate() {
                        let name = file.path.file_name().unwrap_or_default().to_string_lossy();
                        components::table_row(
                            ui,
                            &palette,
                            &columns,
                            &widths,
                            index % 2 == 1,
                            |column, ui| match column {
                                0 => {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(name.as_ref())
                                                .size(tokens::type_scale::BODY)
                                                .color(palette.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(file.path.display().to_string());
                                }
                                1 => {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(
                                                file.modified
                                                    .map(format_modified)
                                                    .unwrap_or_else(|| "unknown".to_owned()),
                                            )
                                            .size(tokens::type_scale::SECONDARY)
                                            .color(palette.text_secondary),
                                        )
                                        .truncate(),
                                    );
                                }
                                2 => {
                                    ui.label(
                                        egui::RichText::new(storage::format_bytes(file.size))
                                            .size(tokens::type_scale::SECONDARY)
                                            .color(palette.text_secondary),
                                    );
                                }
                                _ => {
                                    if components::secondary_button(ui, &palette, "Show").clicked()
                                    {
                                        reveal_error = Some(match reveal_file(&file.path) {
                                            Ok(()) => String::new(),
                                            Err(error) => {
                                                format!("Could not open the file location: {error}")
                                            }
                                        });
                                    }
                                }
                            },
                        );
                    }
                    if let Some(message) = reveal_error {
                        self.analyzer_message = message;
                    }
                }
            });
            egui::CollapsingHeader::new(
                egui::RichText::new("File types").size(tokens::type_scale::CARD_TITLE),
            )
            .show(ui, |ui| {
                let matching_types = report
                    .file_types
                    .iter()
                    .any(|(kind, _)| search.is_empty() || kind.to_lowercase().contains(&search));
                if !matching_types {
                    components::caption(ui, &palette, "No file types match this filter.");
                }
                let type_columns = [
                    components::Column::new("Type", 0.0),
                    components::Column::new("Size", 140.0).right(),
                ];
                let type_widths = components::table_widths(ui.available_width(), &type_columns);
                components::table_header(ui, &palette, &type_columns, &type_widths);
                for (index, (kind, size)) in report
                    .file_types
                    .iter()
                    .filter(|(kind, _)| search.is_empty() || kind.to_lowercase().contains(&search))
                    .enumerate()
                {
                    components::table_row(
                        ui,
                        &palette,
                        &type_columns,
                        &type_widths,
                        index % 2 == 1,
                        |column, ui| {
                            let text = if column == 0 {
                                egui::RichText::new(kind)
                                    .size(tokens::type_scale::BODY)
                                    .color(palette.text_primary)
                            } else {
                                egui::RichText::new(storage::format_bytes(*size))
                                    .size(tokens::type_scale::SECONDARY)
                                    .color(palette.text_secondary)
                            };
                            ui.add(egui::Label::new(text).truncate());
                        },
                    );
                }
            });
        }
    }
}

fn reveal_file(path: &std::path::Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg("/select,")
            .arg(path)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "File Explorer is only available on Windows",
        ))
    }
}

fn render_drive_card(
    ui: &mut egui::Ui,
    palette: &Palette,
    config: &AppConfig,
    drive: &DriveInfo,
    prominent: bool,
) {
    let free_percent = 100.0 - drive.used_percent();
    let color = components::capacity_color(
        palette,
        free_percent,
        config.warning_free_percent,
        config.critical_free_percent,
    );
    let used = storage::format_bytes(drive.used_bytes());
    let free = storage::format_bytes(drive.free_bytes);
    let total = storage::format_bytes(drive.total_bytes);
    let status = if free_percent <= config.critical_free_percent {
        Tone::Danger
    } else if free_percent <= config.warning_free_percent {
        Tone::Warning
    } else {
        Tone::Success
    };
    let row = components::CapacityRow {
        root: &drive.root,
        label: &drive.label,
        kind: &drive.drive_type,
        used_fraction: (drive.used_percent() / 100.0) as f32,
        free_percent,
        used: &used,
        free: &free,
        total: &total,
        prominent,
        status,
    };
    components::capacity_card(ui, palette, &row, color);
}

/// Centres page content on wide windows so lines of text stay readable.
fn page_content(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let max = tokens::layout::CONTENT_MAX_WIDTH;
    let available = ui.available_width();
    if available > max + 1.0 {
        let padding = (available - max) / 2.0;
        ui.horizontal(|ui| {
            ui.add_space(padding);
            ui.vertical(|ui| {
                ui.set_width(max);
                add(ui);
            });
        });
    } else {
        add(ui);
    }
}

/// Idle frames must not repeat themselves: a fast poll is only scheduled while a one-shot
/// worker is running, and a watching interval is polled roughly once per check.
fn repaint_delay(task_running: bool, watch_interval_minutes: Option<u32>) -> Option<Duration> {
    if task_running {
        return Some(Duration::from_millis(150));
    }
    watch_interval_minutes.map(|minutes| Duration::from_secs(u64::from(minutes) * 60 + 2))
}

/// Takes one finished capacity report out of a receiver, if any is waiting.
fn take_report(
    receiver: &mut Option<Receiver<io::Result<Report>>>,
) -> Option<Result<Report, String>> {
    let outcome = receiver.as_ref().map(Receiver::try_recv);
    match outcome {
        Some(Ok(Ok(report))) => {
            *receiver = None;
            Some(Ok(report))
        }
        Some(Ok(Err(error))) => {
            *receiver = None;
            Some(Err(format!("The capacity check failed: {error}")))
        }
        Some(Err(TryRecvError::Disconnected)) => {
            *receiver = None;
            Some(Err("The capacity check stopped unexpectedly.".to_owned()))
        }
        Some(Err(TryRecvError::Empty)) | None => None,
    }
}

fn format_modified(modified: SystemTime) -> String {
    match SystemTime::now().duration_since(modified) {
        Ok(age) if age.as_secs() < 60 => "just now".to_owned(),
        Ok(age) if age.as_secs() < 3600 => format!("{}m ago", age.as_secs() / 60),
        Ok(age) if age.as_secs() < 86400 => format!("{}h ago", age.as_secs() / 3600),
        Ok(age) => format!("{}d ago", age.as_secs() / 86400),
        Err(_) => "in the future".to_owned(),
    }
}

impl eframe::App for DiskPilotApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.theme.refresh(Instant::now());
        self.palette = self.theme.apply(context);
        let palette = self.palette;
        self.poll_drives();
        self.poll_scan();
        self.poll_relocation();
        self.poll_junction();
        self.poll_automation();
        self.poll_cleanup();
        let task_running = self.loading
            || self.scan_receiver.is_some()
            || self.folder_picker.is_some()
            || self.relocation_receiver.is_some()
            || self.relocation_picker.is_some()
            || self.junction_check.is_some()
            || self.junction_removal.is_some()
            || self.automation_check.is_some()
            || self.cleanup_scan.is_some()
            || self.cleanup_run.is_some();
        // A running watcher wakes on its own schedule; polling it once per interval keeps
        // the idle frame rate at zero instead of repainting every 150 ms.
        let watching = self
            .automation_events
            .is_some()
            .then_some(self.config.automation.check_interval_minutes);
        if let Some(delay) = repaint_delay(task_running, watching) {
            context.request_repaint_after(delay);
        }
        egui::SidePanel::left("navigation")
            .resizable(false)
            .default_width(tokens::layout::SIDEBAR_WIDTH)
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar)
                    .inner_margin(egui::Margin::symmetric(
                        tokens::space::MD as i8,
                        tokens::space::MD as i8,
                    )),
            )
            .show(context, |ui| self.navigation(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.background)
                    .inner_margin(egui::Margin::same(tokens::layout::CONTENT_PADDING as i8)),
            )
            .show(context, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        page_content(ui, |ui| match self.page {
                            Page::Dashboard => self.dashboard(ui),
                            Page::Settings => self.settings(ui),
                            Page::Analyzer => self.analyzer(ui),
                            Page::Relocation => self.relocation(ui),
                            Page::Automation => self.automation_page(ui),
                            Page::Activity => self.activity_page(ui),
                            Page::Cleanup => self.cleanup_page(ui),
                        });
                    });
            });
    }
}

impl Drop for DiskPilotApp {
    fn drop(&mut self) {
        self.automation_watcher = None;
        if let Some(cancel) = &self.cleanup_scan_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        if let Some(cancel) = &self.cleanup_run_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        if let Some(cancel) = &self.scan_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        if let Some(cancel) = &self.relocation_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::{Blocked, Candidate, DriveStatus};
    use crate::ui::{theme::ThemeMode, tokens};

    fn app() -> DiskPilotApp {
        DiskPilotApp::new(AppConfig::default())
    }

    fn raw_input(width: f32, height: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, height),
            )),
            ..egui::RawInput::default()
        }
    }

    #[test]
    fn every_page_renders_in_both_themes() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let mut app = app();
            let context = egui::Context::default();
            app.theme.set_mode(mode);
            app.palette = app.theme.apply(&context);
            let output = context.run(raw_input(900.0, 620.0), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    app.dashboard(ui);
                    app.analyzer(ui);
                    app.relocation(ui);
                    app.automation_page(ui);
                    app.activity_page(ui);
                    app.settings(ui);
                });
                egui::SidePanel::left("navigation").show(context, |ui| app.navigation(ui));
            });
            assert!(
                !output.shapes.is_empty(),
                "{mode:?} pages must draw something"
            );
            let expected = if mode == ThemeMode::Light {
                tokens::LIGHT.background
            } else {
                tokens::DARK.background
            };
            assert_eq!(app.palette.background, expected, "{mode:?} was not applied");
            assert_eq!(
                context.style().visuals.panel_fill,
                expected,
                "the egui style must follow the selected theme"
            );
        }
    }

    #[test]
    fn dashboard_renders_reported_system_and_secondary_drives_without_scanning() {
        let mut app = app();
        app.loading = false;
        app.drives = vec![
            DriveInfo {
                root: "C:\\".to_owned(),
                label: "System".to_owned(),
                drive_type: "Fixed drive".to_owned(),
                total_bytes: 100,
                free_bytes: 5,
            },
            DriveInfo {
                root: "D:\\".to_owned(),
                label: "Data".to_owned(),
                drive_type: "Fixed drive".to_owned(),
                total_bytes: 200,
                free_bytes: 120,
            },
        ];
        let context = egui::Context::default();
        app.palette = app.theme.apply(&context);
        let output = context.run(raw_input(900.0, 620.0), |context| {
            egui::CentralPanel::default().show(context, |ui| app.dashboard(ui));
        });

        assert!(
            output.shapes.len() > 20,
            "drive cards and actions must render"
        );
        assert!(
            app.scan_receiver.is_none(),
            "the dashboard must never start a scan"
        );
        assert!(
            app.cleanup_scan.is_none(),
            "the dashboard must not start cleanup"
        );
    }

    #[test]
    fn drive_scan_target_comes_only_from_detected_local_drives() {
        let mut app = app();
        app.drives = vec![
            DriveInfo {
                root: "C:\\".to_owned(),
                label: "System".to_owned(),
                drive_type: "Fixed drive".to_owned(),
                total_bytes: 100,
                free_bytes: 40,
            },
            DriveInfo {
                root: "D:\\".to_owned(),
                label: "USB".to_owned(),
                drive_type: "Removable drive".to_owned(),
                total_bytes: 100,
                free_bytes: 40,
            },
            DriveInfo {
                root: "N:\\".to_owned(),
                label: "Network".to_owned(),
                drive_type: "Network drive".to_owned(),
                total_bytes: 100,
                free_bytes: 40,
            },
        ];

        assert_eq!(
            app.selected_scan_drive().map(|drive| drive.root.as_str()),
            Some("C:\\")
        );
        app.scan_drive = "D:\\".to_owned();
        assert_eq!(
            app.selected_scan_drive().map(|drive| drive.root.as_str()),
            Some("D:\\")
        );
        app.scan_drive = "N:\\".to_owned();
        assert!(app.selected_scan_drive().is_none());
        app.scan_drive = "E:\\".to_owned();
        assert!(app.selected_scan_drive().is_none());
    }

    #[test]
    fn an_idle_interface_schedules_no_repeated_repaints() {
        let mut app = app();
        assert!(app.loading, "startup reads the drive list once");
        // Once that read lands, nothing should keep asking for frames.
        app.loading = false;
        app.receiver = None;
        let task_running = app.scan_receiver.is_some()
            || app.folder_picker.is_some()
            || app.relocation_receiver.is_some()
            || app.relocation_picker.is_some()
            || app.junction_check.is_some()
            || app.junction_removal.is_some()
            || app.automation_check.is_some();
        assert!(!task_running, "a fresh app runs no background task");
        assert_eq!(
            repaint_delay(task_running, None),
            None,
            "a quiet app must not ask for frames"
        );
        app.loading = true;
        assert_eq!(
            repaint_delay(app.loading, None),
            Some(Duration::from_millis(150))
        );
        app.loading = false;
        assert_eq!(
            repaint_delay(false, Some(15)),
            Some(Duration::from_secs(15 * 60 + 2)),
            "watching only wakes once per check interval"
        );
    }

    fn cleanup_summary(root: &str) -> CleanupSummary {
        CleanupSummary {
            root: PathBuf::from(root),
            at: SystemTime::now(),
            min_age_days: 7,
            candidates: vec![
                cleanup::Candidate {
                    path: PathBuf::from(format!(r"{root}\old.tmp")),
                    bytes: 4096,
                    modified: Some(SystemTime::now()),
                    category: cleanup::Category::TempFile,
                },
                cleanup::Candidate {
                    path: PathBuf::from(format!(r"{root}\busy.tmp")),
                    bytes: 1024,
                    modified: None,
                    category: cleanup::Category::TempFile,
                },
            ],
            bytes_total: 5120,
            skipped: cleanup::Skipped {
                too_young: 3,
                not_matching: 12,
                links: 1,
                unreadable: 0,
                capped: false,
            },
            warnings: vec!["The list stopped early.".to_owned()],
        }
    }

    const SCRATCH_TEMP: &str = r"C:\Users\you\AppData\Local\Temp";

    #[test]
    fn the_cleanup_page_renders_empty_scanned_and_selected() {
        let context = egui::Context::default();
        let mut app = app();
        app.theme.apply(&context);
        app.palette = app.theme.palette;
        let idle = context.run(raw_input(820.0, 560.0), |context| {
            egui::CentralPanel::default().show(context, |ui| app.cleanup_page(ui));
        });
        assert!(
            !idle.shapes.is_empty(),
            "the page must draw its intro and empty state"
        );

        app.cleanup_summary = Some(cleanup_summary(SCRATCH_TEMP));
        app.cleanup_selected
            .push(PathBuf::from(format!(r"{SCRATCH_TEMP}\old.tmp")));
        app.confirm_cleanup = true;
        let scanned = context.run(raw_input(820.0, 560.0), |context| {
            egui::CentralPanel::default().show(context, |ui| app.cleanup_page(ui));
        });
        assert!(
            scanned.shapes.len() > idle.shapes.len(),
            "a populated scan must draw more than an empty one"
        );
    }

    #[test]
    fn a_finished_recycle_run_updates_the_list_and_history() {
        let mut app = app();
        app.cleanup_summary = Some(cleanup_summary(SCRATCH_TEMP));
        app.cleanup_selected = vec![PathBuf::from(format!(r"{SCRATCH_TEMP}\old.tmp"))];
        let (sender, receiver) = mpsc::channel();
        app.cleanup_run = Some(receiver);
        sender
            .send(CleanupOutcome {
                recycled: vec![PathBuf::from(format!(r"{SCRATCH_TEMP}\old.tmp"))],
                recycled_bytes: 4096,
                failures: Vec::new(),
                cancelled: false,
            })
            .expect("queue a completed run");

        let before = app.activity.len();
        app.poll_cleanup();
        assert_eq!(app.activity.len(), before + 1, "the run must be recorded");
        let entry = app.activity.last().expect("recorded entry");
        assert_eq!(entry.action, Action::Cleanup);
        assert_eq!(entry.status, Status::Success);
        assert_eq!(entry.files, 1);
        assert_eq!(entry.bytes, 4096);
        let summary = app.cleanup_summary.clone().expect("summary kept");
        assert_eq!(summary.candidates.len(), 1, "recycled files leave the list");
        assert_eq!(
            summary.bytes_total, 1024,
            "the estimate follows what remains"
        );
        assert!(
            app.cleanup_selected.is_empty(),
            "stale selections are dropped"
        );
        assert!(app.cleanup_run.is_none());
    }

    #[test]
    fn a_partial_recycle_run_is_reported_as_partial() {
        let mut app = app();
        app.cleanup_summary = Some(cleanup_summary(SCRATCH_TEMP));
        let (sender, receiver) = mpsc::channel();
        app.cleanup_run = Some(receiver);
        sender
            .send(CleanupOutcome {
                recycled: vec![PathBuf::from(format!(r"{SCRATCH_TEMP}\old.tmp"))],
                recycled_bytes: 4096,
                failures: vec![(
                    PathBuf::from(format!(r"{SCRATCH_TEMP}\busy.tmp")),
                    "the file is open in another program".to_owned(),
                )],
                cancelled: false,
            })
            .expect("queue a partial run");
        app.poll_cleanup();
        let entry = app.activity.last().expect("recorded entry");
        assert_eq!(entry.status, Status::Partial);
        assert!(app.cleanup_message.contains("could not be removed"));
        assert_eq!(app.cleanup_tone, Tone::Warning);
    }

    #[test]
    fn a_refused_cleanup_scan_lists_nothing_and_logs_nothing() {
        let mut app = app();
        let (sender, receiver) = mpsc::channel();
        app.cleanup_scan = Some(receiver);
        sender
            .send(Err(
                "C:\\Windows\\Temp is inside the Windows location C:\\WINDOWS, which DiskPilot never cleans."
                    .to_owned(),
            ))
            .expect("queue a refusal");
        let before = app.activity.len();
        app.poll_cleanup();
        assert!(app.cleanup_message.contains("never cleans"));
        assert_eq!(app.cleanup_tone, Tone::Danger);
        assert!(app.cleanup_summary.is_none(), "no list after a refusal");
        assert_eq!(
            app.activity.len(),
            before,
            "a refused scan is not an operation on user data"
        );
    }

    #[test]
    fn the_stored_theme_mode_is_restored_on_startup() {
        let config = AppConfig::default();
        assert_eq!(config.theme, ThemeMode::Dark, "a new install starts dark");
        let app = DiskPilotApp::new(config);
        assert_eq!(app.theme.mode, ThemeMode::Dark);
        assert_eq!(app.palette, tokens::DARK);

        let mut light = AppConfig::default();
        light.theme = ThemeMode::Light;
        let app = DiskPilotApp::new(light);
        assert_eq!(app.palette, tokens::LIGHT);
    }

    #[test]
    fn populated_pages_render_too() {
        let mut app = app();
        app.activity.push(Entry {
            at: activity::now_secs(),
            action: Action::Move,
            status: Status::Partial,
            path: r"C:\Users\you\Downloads".to_owned(),
            target: r"D:\UserData\Downloads".to_owned(),
            bytes: 12 * 1024 * 1024,
            files: 3,
            message: "Source cleanup was cancelled after the junction was created.".to_owned(),
        });
        app.automation_report = Some(Report {
            at: SystemTime::now(),
            drives: vec![DriveStatus {
                root: "C:".to_owned(),
                label: "System".to_owned(),
                free_bytes: 2 * 1024 * 1024 * 1024,
                total_bytes: 200 * 1024 * 1024 * 1024,
                level: Level::Critical,
            }],
            candidates: vec![Candidate {
                rule: "Downloads".to_owned(),
                source: PathBuf::from(r"C:\Users\you\Downloads"),
                destination: PathBuf::from(r"D:\UserData\Downloads"),
                junction: true,
                drive_level: Level::Critical,
                note: "C: has 2.0 GiB free (critical)".to_owned(),
            }],
            blocked: vec![Blocked {
                rule: "Videos".to_owned(),
                reason: "the destination drive is not available right now.".to_owned(),
            }],
        });
        app.junction_info = Some((
            PathBuf::from(r"C:\Users\you\Downloads"),
            LinkKind::Junction {
                target: PathBuf::from(r"D:\UserData\Downloads"),
            },
        ));
        app.confirm_move = true;
        app.confirm_junction_removal = true;
        app.confirm_clear_activity = true;
        app.confirm_rule_remove = Some(0);
        let context = egui::Context::default();
        app.palette = app.theme.apply(&context);
        let output = context.run(raw_input(700.0, 480.0), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                app.relocation(ui);
                app.automation_page(ui);
                app.activity_page(ui);
            });
        });
        assert!(
            !output.shapes.is_empty(),
            "the populated pages must draw something"
        );
    }

    #[test]
    fn history_filters_narrow_the_visible_entries() {
        let moved = Entry::new(Action::Move, Status::Success, "moved");
        let scanned = Entry::new(Action::Scan, Status::Success, "scanned");
        let linked = Entry::new(Action::JunctionRemove, Status::Success, "unlinked");
        let watched = Entry::new(Action::Automation, Status::Info, "watching");
        assert!(ActivityFilter::All.matches(&watched));
        assert!(ActivityFilter::Moves.matches(&moved));
        assert!(!ActivityFilter::Moves.matches(&scanned));
        assert!(ActivityFilter::Scans.matches(&scanned));
        assert!(ActivityFilter::Junctions.matches(&linked));
        assert!(ActivityFilter::Automation.matches(&watched));
        let cleaned = Entry::new(Action::Cleanup, Status::Success, "recycled");
        assert!(ActivityFilter::Cleanups.matches(&cleaned));
        assert!(!ActivityFilter::Cleanups.matches(&moved));
        assert!(ActivityFilter::All.matches(&cleaned));
    }

    #[test]
    fn an_inspection_result_for_another_path_is_ignored() {
        let mut app = app();
        app.junction_path = r"D:\Current".to_owned();
        let (sender, receiver) = mpsc::channel();
        app.junction_check = Some(receiver);
        sender
            .send((
                PathBuf::from(r"C:\Stale"),
                Ok(LinkKind::Junction {
                    target: PathBuf::from(r"D:\Old"),
                }),
            ))
            .expect("queue a stale result");
        app.poll_junction();
        assert!(
            app.junction_info.is_none(),
            "a stale result must not be shown"
        );

        let (sender, receiver) = mpsc::channel();
        app.junction_check = Some(receiver);
        sender
            .send((PathBuf::from(r"D:\Current"), Ok(LinkKind::Plain)))
            .expect("queue a matching result");
        app.poll_junction();
        assert!(matches!(app.junction_info, Some((_, LinkKind::Plain))));
    }

    #[test]
    fn a_suggestion_prefills_the_relocation_pair() {
        let mut app = app();
        app.relocation_junction = false;
        let candidate = Candidate {
            rule: "Downloads".to_owned(),
            source: PathBuf::from(r"C:\Users\you\Downloads"),
            destination: PathBuf::from(r"D:\UserData\Downloads"),
            junction: true,
            drive_level: Level::Critical,
            note: String::new(),
        };
        app.prepare_candidate(&candidate);
        assert_eq!(app.relocation_source, r"C:\Users\you\Downloads");
        assert_eq!(app.relocation_parent, r"D:\UserData");
        assert!(app.relocation_junction);
        assert!(app.relocation_plan.is_none());
        assert_eq!(app.page, Page::Relocation);
    }
}
