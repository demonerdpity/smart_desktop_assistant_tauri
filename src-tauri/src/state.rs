use std::{
  path::PathBuf,
  sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
    Arc,
  },
  time::Duration,
};

use tauri::{AppHandle, Manager, Runtime};

use crate::{
  config::{load_or_create_config, AppConfig},
  db,
  organizer::OrganizerCommand,
};

#[derive(Clone, Debug)]
pub struct AppPaths {
  pub app_data_dir: PathBuf,
  pub db_path: PathBuf,
  pub config_path: PathBuf,
  pub logs_dir: PathBuf,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

struct Inner {
  stop: AtomicBool,
  organizer_enabled: AtomicBool,
  clipboard_enabled: AtomicBool,

  paths: AppPaths,
  config: AppConfig,

  organizer_tx: mpsc::Sender<OrganizerCommand>,
}

impl AppState {
  pub fn init<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<(Self, mpsc::Receiver<OrganizerCommand>)> {
    let app_data_dir = app.path().app_data_dir()?;
    let logs_dir = app.path().app_log_dir()?;

    let data_dir = app_data_dir.join("data");
    std::fs::create_dir_all(&data_dir)?;
    std::fs::create_dir_all(&logs_dir)?;

    let db_path = data_dir.join("smart.db");
    let config_path = app_data_dir.join("config.json");

    let config = load_or_create_config(&config_path)?;

    db::init_db(&db_path).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

    let (organizer_tx, organizer_rx) = mpsc::channel();

    let state = Self(Arc::new(Inner {
      stop: AtomicBool::new(false),
      organizer_enabled: AtomicBool::new(true),
      clipboard_enabled: AtomicBool::new(true),
      paths: AppPaths {
        app_data_dir,
        db_path,
        config_path,
        logs_dir,
      },
      config,
      organizer_tx,
    }));

    Ok((state, organizer_rx))
  }

  pub fn paths(&self) -> &AppPaths {
    &self.0.paths
  }

  pub fn config(&self) -> &AppConfig {
    &self.0.config
  }

  pub fn organizer_sender(&self) -> mpsc::Sender<OrganizerCommand> {
    self.0.organizer_tx.clone()
  }

  pub fn is_stopped(&self) -> bool {
    self.0.stop.load(Ordering::Relaxed)
  }

  pub fn request_stop(&self) {
    self.0.stop.store(true, Ordering::SeqCst);
    let _ = self.0.organizer_tx.send(OrganizerCommand::ScanNow);
  }

  pub fn is_organizer_enabled(&self) -> bool {
    self.0.organizer_enabled.load(Ordering::Relaxed)
  }

  pub fn is_clipboard_enabled(&self) -> bool {
    self.0.clipboard_enabled.load(Ordering::Relaxed)
  }

  pub fn toggle_organizer(&self) -> bool {
    let new_value = !self.is_organizer_enabled();
    self.0.organizer_enabled.store(new_value, Ordering::SeqCst);
    if new_value {
      let _ = self.0.organizer_tx.send(OrganizerCommand::ScanNow);
    }
    new_value
  }

  pub fn toggle_clipboard(&self) -> bool {
    let new_value = !self.is_clipboard_enabled();
    self.0.clipboard_enabled.store(new_value, Ordering::SeqCst);
    new_value
  }

  pub fn sleep_or_stop(&self, duration: Duration) -> bool {
    if self.is_stopped() {
      return true;
    }
    std::thread::sleep(duration);
    self.is_stopped()
  }
}

