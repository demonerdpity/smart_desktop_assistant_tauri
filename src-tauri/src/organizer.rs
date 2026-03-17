use std::{
  fs,
  path::{Path, PathBuf},
  sync::mpsc,
  time::{Duration, Instant},
};

use log::{info, warn};
use windows::{
  core::PCWSTR,
  Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Storage::FileSystem::{
      FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
      FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
      FILE_NOTIFY_CHANGE_SIZE,
    },
    System::Threading::WaitForSingleObject,
  },
};

use crate::state::AppState;

pub enum OrganizerCommand {
  ScanNow,
}

const TEMP_EXTENSIONS: &[&str] = &[".crdownload", ".tmp", ".part"];

fn classify_category(ext: &str) -> &'static str {
  let ext = ext.to_ascii_lowercase();

  const IMAGES: &[&str] = &[".jpg", ".jpeg", ".png", ".gif", ".webp"];
  const VIDEOS: &[&str] = &[".mp4", ".mkv", ".avi", ".mov"];
  const DOCUMENTS: &[&str] = &[
    ".pdf", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".txt",
  ];
  const ARCHIVES: &[&str] = &[".zip", ".rar", ".7z", ".tar", ".gz"];
  const INSTALLERS: &[&str] = &[".exe", ".msi"];
  const CODE: &[&str] = &[".py", ".js", ".ts", ".vue", ".json", ".html", ".css"];

  if IMAGES.contains(&ext.as_str()) {
    "Images"
  } else if VIDEOS.contains(&ext.as_str()) {
    "Videos"
  } else if DOCUMENTS.contains(&ext.as_str()) {
    "Documents"
  } else if ARCHIVES.contains(&ext.as_str()) {
    "Archives"
  } else if INSTALLERS.contains(&ext.as_str()) {
    "Installers"
  } else if CODE.contains(&ext.as_str()) {
    "Code"
  } else {
    "Others"
  }
}

fn is_temp_file(path: &Path) -> bool {
  match path.extension().and_then(|s| s.to_str()) {
    None => false,
    Some(ext) => {
      let dot = format!(".{ext}").to_ascii_lowercase();
      TEMP_EXTENSIONS.contains(&dot.as_str())
    }
  }
}

fn dedupe_destination(dest: &Path) -> PathBuf {
  if !dest.exists() {
    return dest.to_path_buf();
  }

  let parent = dest.parent().unwrap_or_else(|| Path::new("."));
  let stem = dest
    .file_stem()
    .and_then(|s| s.to_str())
    .unwrap_or("file")
    .to_string();
  let suffix = dest.extension().and_then(|s| s.to_str()).unwrap_or("");

  for i in 1..10000 {
    let name = if suffix.is_empty() {
      format!("{stem}({i})")
    } else {
      format!("{stem}({i}).{suffix}")
    };
    let candidate = parent.join(name);
    if !candidate.exists() {
      return candidate;
    }
  }
  dest.to_path_buf()
}

fn wait_file_ready(path: &Path, state: &AppState, timeout: Duration) -> bool {
  let deadline = Instant::now() + timeout;
  let mut last_size: Option<u64> = None;
  let mut stable_since: Option<Instant> = None;

  while Instant::now() < deadline && !state.is_stopped() {
    let meta = match fs::metadata(path) {
      Ok(m) => m,
      Err(_) => return false,
    };
    if !meta.is_file() {
      return false;
    }

    let size = meta.len();
    if Some(size) == last_size {
      let since = stable_since.get_or_insert_with(Instant::now);
      if since.elapsed() >= Duration::from_secs(1) {
        if fs::File::open(path).is_ok() {
          return true;
        }
      }
    } else {
      last_size = Some(size);
      stable_since = None;
    }

    std::thread::sleep(Duration::from_millis(200));
  }
  false
}

fn organize_file(downloads_path: &Path, path: &Path, state: &AppState) {
  if state.is_stopped() {
    return;
  }
  if !path.exists() || !path.is_file() {
    return;
  }

  if is_temp_file(path) {
    return;
  }

  if path.parent().and_then(|p| p.canonicalize().ok())
    != downloads_path.canonicalize().ok()
  {
    return;
  }

  let ext = path
    .extension()
    .and_then(|s| s.to_str())
    .map(|s| format!(".{s}"))
    .unwrap_or_default();

  let category = classify_category(&ext);
  let dest_dir = downloads_path.join(category);
  let _ = fs::create_dir_all(&dest_dir);

  if !wait_file_ready(path, state, Duration::from_secs(30)) {
    return;
  }

  let dest = dedupe_destination(&dest_dir.join(path.file_name().unwrap_or_default()));
  match fs::rename(path, &dest) {
    Ok(_) => info!("Moved {:?} -> {:?}", path.file_name(), dest),
    Err(e) => warn!("Move failed {:?} -> {:?}: {}", path, dest, e),
  }
}

fn scan_once(downloads_path: &Path, state: &AppState) {
  let entries = match fs::read_dir(downloads_path) {
    Ok(e) => e,
    Err(_) => return,
  };

  for entry in entries.flatten() {
    if state.is_stopped() {
      return;
    }
    let path = entry.path();
    if path.is_file() {
      organize_file(downloads_path, &path, state);
    }
  }
}

fn to_wide_null_terminated(path: &Path) -> Vec<u16> {
  use std::os::windows::ffi::OsStrExt;
  path
    .as_os_str()
    .encode_wide()
    .chain(std::iter::once(0))
    .collect()
}

fn start_change_notification(downloads_path: &Path) -> Option<HANDLE> {
  let wide = to_wide_null_terminated(downloads_path);
  let flags = FILE_NOTIFY_CHANGE_FILE_NAME
    | FILE_NOTIFY_CHANGE_DIR_NAME
    | FILE_NOTIFY_CHANGE_SIZE
    | FILE_NOTIFY_CHANGE_LAST_WRITE;

  unsafe { FindFirstChangeNotificationW(PCWSTR(wide.as_ptr()), false, flags) }.ok()
}

pub fn start_organizer(state: AppState, rx: mpsc::Receiver<OrganizerCommand>) {
  std::thread::spawn(move || {
    let downloads_path = state.config().downloads_path.clone();
    let scan_interval = Duration::from_secs(state.config().scan_interval.max(30));

    info!("Organizer started. downloads_path={:?}", downloads_path);

    let mut change_handle = if downloads_path.exists() {
      start_change_notification(&downloads_path)
    } else {
      None
    };

    let mut last_scan = Instant::now() - scan_interval;
    let mut pending_scan = true;
    let mut last_scan_attempt = Instant::now() - Duration::from_secs(5);

    while !state.is_stopped() {
      if !state.is_organizer_enabled() {
        std::thread::sleep(Duration::from_millis(200));
        continue;
      }

      while let Ok(cmd) = rx.try_recv() {
        match cmd {
          OrganizerCommand::ScanNow => pending_scan = true,
        }
      }

      if last_scan.elapsed() >= scan_interval {
        pending_scan = true;
      }

      if pending_scan && last_scan_attempt.elapsed() >= Duration::from_secs(2) {
        last_scan_attempt = Instant::now();
        if downloads_path.exists() {
          scan_once(&downloads_path, &state);
          last_scan = Instant::now();
        }
        pending_scan = false;
      }

      if let Some(handle) = change_handle {
        let wait = unsafe { WaitForSingleObject(handle, 250) };
        if wait == WAIT_OBJECT_0 {
          pending_scan = true;
          unsafe {
            let _ = FindNextChangeNotification(handle);
          }
        } else if wait != WAIT_TIMEOUT {
          unsafe {
            let _ = FindCloseChangeNotification(handle);
          }
          change_handle = None;
        }
      } else {
        if downloads_path.exists() {
          change_handle = start_change_notification(&downloads_path);
        }
        std::thread::sleep(Duration::from_millis(250));
      }
    }

    if let Some(handle) = change_handle {
      unsafe {
        let _ = FindCloseChangeNotification(handle);
      }
    }

    info!("Organizer stopped");
  });
}
