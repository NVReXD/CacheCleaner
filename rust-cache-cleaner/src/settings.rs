use crate::presets::{CleanPreset, local_app_data_dir};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Stored preset IDs; `None` means first launch (use each preset's `default_enabled`).
    pub selected_preset_ids: Option<Vec<String>>,
    pub auto_clean_at_startup: bool,
    /// Only delete files older than this many hours (`0` = no age filter).
    pub min_age_hours: u64,
    pub custom_paths: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            selected_preset_ids: None,
            auto_clean_at_startup: false,
            min_age_hours: 24,
            custom_paths: Vec::new(),
        }
    }
}

pub struct SettingsService {
    settings_path: PathBuf,
}

impl SettingsService {
    pub fn new() -> Self {
        let directory = local_app_data_dir().join("CacheCleaner");
        let _ = fs::create_dir_all(&directory);

        Self {
            settings_path: directory.join("settings.json"),
        }
    }

    pub fn load(&self) -> AppSettings {
        let Ok(contents) = fs::read_to_string(&self.settings_path) else {
            return AppSettings::default();
        };

        serde_json::from_str(&contents).unwrap_or_default()
    }

    pub fn save(&self, settings: &AppSettings) -> Result<()> {
        if let Some(parent) = self.settings_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("could not create {}", parent.display()))?;
        }

        let json =
            serde_json::to_string_pretty(settings).context("could not serialize settings")?;
        fs::write(&self.settings_path, json)
            .with_context(|| format!("could not write {}", self.settings_path.display()))
    }
}

/// Resolves initial checkbox state from saved preset IDs (or preset defaults on first run).
pub fn build_selected_state(presets: &[CleanPreset], saved_ids: &Option<Vec<String>>) -> Vec<bool> {
    match saved_ids {
        None => presets.iter().map(|p| p.default_enabled).collect(),
        Some(ids) => {
            let set: HashSet<&str> = ids.iter().map(String::as_str).collect();
            presets.iter().map(|p| set.contains(p.id)).collect()
        }
    }
}
