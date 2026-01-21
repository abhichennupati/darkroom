use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const CONFIG_FILENAME: &str = "config.toml";
const CONFIG_VERSION: &str = "1.0";

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub version: String,
    pub created_at: DateTime<Utc>,
    pub preferences: Preferences,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Preferences {
    pub organize_by_date: bool,
    pub date_format: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            organize_by_date: true,
            date_format: "YYYY/MM".to_string(),
        }
    }
}

impl Config {
    pub fn new() -> Self {
        Self {
            version: CONFIG_VERSION.to_string(),
            created_at: Utc::now(),
            preferences: Preferences::default(),
        }
    }

    pub fn config_path(working_dir: &Path) -> std::path::PathBuf {
        working_dir.join(CONFIG_FILENAME)
    }

    pub fn exists(working_dir: &Path) -> bool {
        Self::config_path(working_dir).exists()
    }

    pub fn load(working_dir: &Path) -> Result<Self, String> {
        let config_path = Self::config_path(working_dir);
        let contents = fs::read_to_string(&config_path)
            .map_err(|e| format!("Failed to read config file: {}", e))?;
        toml::from_str(&contents)
            .map_err(|e| format!("Failed to parse config file: {}", e))
    }

    pub fn save(&self, working_dir: &Path) -> Result<(), String> {
        let config_path = Self::config_path(working_dir);
        let contents = toml::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {}", e))?;
        fs::write(&config_path, contents)
            .map_err(|e| format!("Failed to write config file: {}", e))
    }
}
