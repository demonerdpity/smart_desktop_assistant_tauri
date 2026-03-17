use tauri::{
  menu::{Menu, MenuItem, PredefinedMenuItem},
  tray::TrayIconBuilder,
  AppHandle, Manager, Runtime,
};

use crate::{organizer::OrganizerCommand, state::AppState};

pub fn init_tray<R: Runtime>(app: &AppHandle<R>, state: AppState) -> tauri::Result<()> {
  let icon = tauri::include_image!("icons/32x32.png");

  let organize_now = MenuItem::with_id(app, "organize_now", "Organize Downloads Now", true, None::<&str>)?;
  let open_history = MenuItem::with_id(app, "open_history", "Open Clipboard History", true, None::<&str>)?;
  let toggle_organizer =
    MenuItem::with_id(app, "toggle_organizer", "Pause File Organizer", true, None::<&str>)?;
  let toggle_clipboard =
    MenuItem::with_id(app, "toggle_clipboard", "Pause Clipboard Monitor", true, None::<&str>)?;
  let exit = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>)?;

  let sep1 = PredefinedMenuItem::separator(app)?;
  let sep2 = PredefinedMenuItem::separator(app)?;

  let menu = Menu::with_items(
    app,
    &[
      &organize_now,
      &open_history,
      &sep1,
      &toggle_organizer,
      &toggle_clipboard,
      &sep2,
      &exit,
    ],
  )?;

  let toggle_organizer_item = toggle_organizer.clone();
  let toggle_clipboard_item = toggle_clipboard.clone();
  let state_for_menu = state.clone();

  TrayIconBuilder::new()
    .icon(icon)
    .tooltip("Smart Desktop Assistant")
    .menu(&menu)
    .on_menu_event(move |app, event| {
      match event.id().as_ref() {
        "organize_now" => {
          let _ = state_for_menu
            .organizer_sender()
            .send(OrganizerCommand::ScanNow);
        }
        "open_history" => {
          if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_skip_taskbar(false);
            let _ = window.show();
            let _ = window.set_focus();
          }
        }
        "toggle_organizer" => {
          let enabled = state_for_menu.toggle_organizer();
          let text = if enabled {
            "Pause File Organizer"
          } else {
            "Resume File Organizer"
          };
          let _ = toggle_organizer_item.set_text(text);
        }
        "toggle_clipboard" => {
          let enabled = state_for_menu.toggle_clipboard();
          let text = if enabled {
            "Pause Clipboard Monitor"
          } else {
            "Resume Clipboard Monitor"
          };
          let _ = toggle_clipboard_item.set_text(text);
        }
        "exit" => {
          state_for_menu.request_stop();
          app.exit(0);
        }
        _ => {}
      }
    })
    .build(app)?;

  Ok(())
}
