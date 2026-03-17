mod clipboard;
mod clipboard_monitor;
mod commands;
mod config;
mod db;
mod organizer;
mod state;
mod tray;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(
      tauri_plugin_log::Builder::default()
        .level(log::LevelFilter::Info)
        .build(),
    )
    .setup(|app| {
      let app_handle = app.handle().clone();

      let (state, organizer_rx) = state::AppState::init(&app_handle)?;
      app.manage(state.clone());

      organizer::start_organizer(state.clone(), organizer_rx);
      clipboard_monitor::start_clipboard_monitor(state.clone());
      tray::init_tray(&app_handle, state.clone())?;

      if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
        let _ = window.set_skip_taskbar(true);
      }

      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
      commands::get_status,
      commands::get_clipboard_history,
      commands::copy_to_clipboard,
      commands::organize_downloads_now,
    ])
    .on_window_event(|window, event| {
      if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        let _ = window.hide();
        let _ = window.set_skip_taskbar(true);
      }
    })
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
