use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppConfig {
  pub downloads_path: PathBuf,
  pub scan_interval: u64,
  pub max_clipboard_history: u32,
}

impl Default for AppConfig {
  fn default() -> Self {
    Self {
      downloads_path: PathBuf::from(r"C:\Users\admin\Downloads"),
      scan_interval: 600,
      max_clipboard_history: 1000,
    }
  }
}

pub fn load_or_create_config(config_path: &Path) -> Result<AppConfig, tauri::Error> {
  if !config_path.exists() {
    let config = AppConfig::default();
    save_config(config_path, &config)?;
    return Ok(config);
  }

  let content = std::fs::read_to_string(config_path)?;
  let parsed: Result<AppConfig, _> = serde_json::from_str(&content);
  match parsed {
    Ok(config) => Ok(config),
    Err(_) => {
      let config = AppConfig::default();
      save_config(config_path, &config)?;
      Ok(config)
    }
  }
}

pub fn save_config(config_path: &Path, config: &AppConfig) -> Result<(), tauri::Error> {
  if let Some(parent) = config_path.parent() {
    std::fs::create_dir_all(parent)?;
  }
  let content = serde_json::to_string_pretty(config)?;
  std::fs::write(config_path, content)?;
  Ok(())
}

