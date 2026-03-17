use serde::Serialize;
use tauri::State;

use crate::{clipboard, db, organizer::OrganizerCommand, state::AppState};

#[derive(Debug, Clone, Serialize)]
pub struct AppStatus {
  pub organizer_enabled: bool,
  pub clipboard_enabled: bool,
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> AppStatus {
  AppStatus {
    organizer_enabled: state.is_organizer_enabled(),
    clipboard_enabled: state.is_clipboard_enabled(),
  }
}

#[tauri::command]
pub fn get_clipboard_history(
  state: State<'_, AppState>,
  limit: Option<u32>,
) -> Result<Vec<db::ClipboardEntry>, String> {
  let limit = limit.unwrap_or(50).min(1000);
  db::fetch_clipboard_history(&state.paths().db_path, limit).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn copy_to_clipboard(content: String) -> Result<(), String> {
  clipboard::set_clipboard_text(&content)
}

#[tauri::command]
pub fn organize_downloads_now(state: State<'_, AppState>) -> Result<(), String> {
  state
    .organizer_sender()
    .send(OrganizerCommand::ScanNow)
    .map_err(|e| e.to_string())
}
