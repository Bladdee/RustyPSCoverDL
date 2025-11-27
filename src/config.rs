use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EmulatorConfig {
    pub cover_directory: String,
    pub game_cache: String,
    pub cover_type: i32,
    pub use_ssl: bool,
}

impl Default for EmulatorConfig {
    fn default() -> Self {
        Self {
            cover_directory: String::new(),
            game_cache: String::new(),
            cover_type: 0,
            use_ssl: true,
        }
    }
}

impl EmulatorConfig {
    pub fn default_duckstation() -> Self {
        let userprofile = std::env::var("USERPROFILE").unwrap_or_default();
        Self {
            cover_directory: format!("{}\\Documents\\DuckStation\\covers", userprofile),
            game_cache: format!("{}\\Documents\\DuckStation\\cache\\gamelist.cache", userprofile),
            cover_type: 0,
            use_ssl: true,
        }
    }

    pub fn default_pcsx2() -> Self {
        Self::default()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub duckstation: EmulatorConfig,
    pub pcsx2: EmulatorConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            duckstation: EmulatorConfig::default_duckstation(),
            pcsx2: EmulatorConfig::default_pcsx2(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        if Path::new("pscoverdl.toml").exists() {
            match fs::read_to_string("pscoverdl.toml") {
                Ok(content) => toml::from_str(&content).unwrap_or_default(),
                Err(_) => Self::default(),
            }
        } else {
            Self::default()
        }
    }

    pub fn save(&self) -> Result<(), Box<dyn std::error::Error>> {
        let content = toml::to_string_pretty(self)?;
        fs::write("pscoverdl.toml", content)?;
        Ok(())
    }
}