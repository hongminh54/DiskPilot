use crate::ui::theme::ThemeMode;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

pub const MIN_CHECK_INTERVAL_MINUTES: u32 = 1;
pub const MAX_CHECK_INTERVAL_MINUTES: u32 = 720;
pub const MAX_RULES: usize = 32;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Free-space percentage at or below which a drive is marked as warning.
    pub warning_free_percent: f64,
    /// Free-space percentage at or below which a drive is marked as critical.
    pub critical_free_percent: f64,
    /// Interface appearance: Dark, Light, or follow the Windows app-mode setting.
    pub theme: ThemeMode,
    pub cleanup: CleanupConfig,
    pub automation: AutomationConfig,
}

/// Controls what the Safe Cleanup page is allowed to offer.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanupConfig {
    /// Only files untouched for this many days appear as removable.
    pub min_age_days: u64,
}

impl Default for CleanupConfig {
    fn default() -> Self {
        Self {
            min_age_days: crate::cleanup::DEFAULT_MIN_AGE_DAYS,
        }
    }
}

/// One user-approved folder pair the Automation page may suggest moving.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RelocationRule {
    pub name: String,
    /// Folder the user allows DiskPilot to suggest moving.
    pub source: PathBuf,
    /// Existing parent folder on another drive that may receive the data.
    pub destination: PathBuf,
    pub junction: bool,
    pub enabled: bool,
}

impl Default for RelocationRule {
    fn default() -> Self {
        Self {
            name: String::new(),
            source: PathBuf::new(),
            destination: PathBuf::new(),
            junction: false,
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AutomationConfig {
    pub monitor_enabled: bool,
    pub check_interval_minutes: u32,
    /// Suggest relocation once a watched drive drops below this much free space.
    pub warning_free_gb: u64,
    /// Same suggestion, marked as needing attention sooner.
    pub critical_free_gb: u64,
    /// Space that must remain free on the destination drive after a move.
    pub destination_reserve_gb: u64,
    pub rules: Vec<RelocationRule>,
}

impl Default for AutomationConfig {
    fn default() -> Self {
        Self {
            monitor_enabled: false,
            check_interval_minutes: 15,
            warning_free_gb: 15,
            critical_free_gb: 8,
            destination_reserve_gb: 20,
            rules: Vec::new(),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            warning_free_percent: 20.0,
            critical_free_percent: 10.0,
            theme: ThemeMode::default(),
            cleanup: CleanupConfig::default(),
            automation: AutomationConfig::default(),
        }
    }
}

impl AppConfig {
    fn path() -> io::Result<PathBuf> {
        let dirs = ProjectDirs::from("", "DiskPilot", "DiskPilot")
            .ok_or_else(|| io::Error::other("Could not locate the settings directory"))?;
        Ok(dirs.config_dir().join("settings.toml"))
    }

    pub fn load() -> io::Result<Self> {
        let path = Self::path()?;
        let config = match fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }?;
        Ok(config.normalized())
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::path()?;
        let text = toml::to_string_pretty(&self.clone().normalized())
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        crate::persistence::write_atomic(&path, text.as_bytes())
    }

    /// Repairs values that a hand-edited or older settings file may contain.
    pub fn normalized(mut self) -> Self {
        self.warning_free_percent = if self.warning_free_percent.is_finite() {
            self.warning_free_percent.clamp(1.0, 90.0)
        } else {
            Self::default().warning_free_percent
        };
        self.critical_free_percent = if self.critical_free_percent.is_finite() {
            self.critical_free_percent
                .clamp(1.0, self.warning_free_percent)
        } else {
            Self::default()
                .critical_free_percent
                .min(self.warning_free_percent)
        };
        let automation = &mut self.automation;
        automation.check_interval_minutes = automation
            .check_interval_minutes
            .max(MIN_CHECK_INTERVAL_MINUTES);
        if automation.check_interval_minutes > MAX_CHECK_INTERVAL_MINUTES {
            automation.check_interval_minutes = MAX_CHECK_INTERVAL_MINUTES;
        }
        self.cleanup.min_age_days = self.cleanup.min_age_days.clamp(1, 365);
        automation.warning_free_gb = automation.warning_free_gb.clamp(1, 4096);
        automation.critical_free_gb = automation
            .critical_free_gb
            .clamp(1, automation.warning_free_gb);
        automation.destination_reserve_gb = automation.destination_reserve_gb.clamp(1, 4096);
        automation.rules.truncate(MAX_RULES);
        for rule in automation.rules.iter_mut() {
            rule.name = rule.name.trim().chars().take(60).collect();
            rule.source = PathBuf::from(rule.source.to_string_lossy().trim());
            rule.destination = PathBuf::from(rule.destination.to_string_lossy().trim());
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_automation_section_uses_defaults() {
        let config: AppConfig = toml::from_str("warning_free_percent = 30.0").expect("parse");
        assert_eq!(config.warning_free_percent, 30.0);
        assert_eq!(
            config.theme,
            crate::ui::theme::ThemeMode::Dark,
            "an older settings file keeps the dark theme"
        );
        assert!(!config.automation.monitor_enabled);
        assert!(config.automation.rules.is_empty());
    }

    #[test]
    fn theme_choice_survives_a_save_round_trip() {
        let mut config = AppConfig::default();
        config.theme = crate::ui::theme::ThemeMode::System;
        let text = toml::to_string_pretty(&config).expect("serialize");
        assert!(text.contains("System"), "got {text}");
        let parsed: AppConfig = toml::from_str(&text).expect("parse back");
        assert_eq!(parsed.theme, crate::ui::theme::ThemeMode::System);
        assert_eq!(parsed.warning_free_percent, config.warning_free_percent);
    }

    #[test]
    fn normalization_repairs_out_of_range_values() {
        let mut config = AppConfig::default();
        config.warning_free_percent = 120.0;
        config.critical_free_percent = 99.0;
        config.automation.check_interval_minutes = 0;
        config.automation.warning_free_gb = 0;
        config.automation.critical_free_gb = 900;
        config.automation.rules = (0..40)
            .map(|index| RelocationRule {
                name: format!("  rule {index} with a very long name that should be trimmed  "),
                ..RelocationRule::default()
            })
            .collect();
        let config = config.normalized();
        assert_eq!(config.warning_free_percent, 90.0);
        assert_eq!(config.critical_free_percent, 90.0);
        assert_eq!(
            config.automation.check_interval_minutes,
            MIN_CHECK_INTERVAL_MINUTES
        );
        assert_eq!(config.automation.warning_free_gb, 1);
        assert_eq!(config.automation.critical_free_gb, 1);
        assert_eq!(config.automation.rules.len(), MAX_RULES);
        assert_eq!(
            config.automation.rules[0].name.trim(),
            config.automation.rules[0].name
        );
        assert!(config.automation.rules[0].name.chars().count() <= 60);
    }

    #[test]
    fn normalization_repairs_non_finite_thresholds() {
        let mut config = AppConfig::default();
        config.warning_free_percent = f64::NAN;
        config.critical_free_percent = f64::INFINITY;
        let config = config.normalized();
        assert_eq!(config.warning_free_percent, 20.0);
        assert_eq!(config.critical_free_percent, 10.0);
    }

    #[test]
    fn rules_round_trip_through_toml() {
        let mut config = AppConfig::default();
        config.automation.rules.push(RelocationRule {
            name: "Downloads".to_owned(),
            source: PathBuf::from(r"C:\Users\you\Downloads"),
            destination: PathBuf::from(r"D:\UserData"),
            junction: true,
            enabled: true,
        });
        let text = toml::to_string_pretty(&config).expect("serialize");
        let parsed: AppConfig = toml::from_str(&text).expect("parse back");
        assert_eq!(parsed.automation.rules, config.automation.rules);
    }
}
