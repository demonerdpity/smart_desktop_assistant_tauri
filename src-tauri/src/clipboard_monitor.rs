use std::time::Duration;

use log::{info, warn};
use sha2::{Digest, Sha256};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::{clipboard, db, state::AppState};

fn sha256_hex(text: &str) -> String {
  let mut hasher = Sha256::new();
  hasher.update(text.as_bytes());
  let digest = hasher.finalize();
  let mut s = String::with_capacity(digest.len() * 2);
  for b in digest {
    use std::fmt::Write;
    let _ = write!(&mut s, "{:02x}", b);
  }
  s
}

fn now_rfc3339() -> String {
  let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
  now.format(&Rfc3339).unwrap_or_else(|_| String::new())
}

pub fn start_clipboard_monitor(state: AppState) {
  std::thread::spawn(move || {
    info!("Clipboard monitor started");
    let mut last_hash = String::new();

    while !state.is_stopped() {
      if !state.is_clipboard_enabled() {
        std::thread::sleep(Duration::from_millis(200));
        continue;
      }

      let text = match clipboard::get_clipboard_text() {
        Some(t) => t,
        None => {
          std::thread::sleep(Duration::from_millis(500));
          continue;
        }
      };

      if text.trim().is_empty() {
        std::thread::sleep(Duration::from_millis(500));
        continue;
      }

      let hash = sha256_hex(&text);
      if hash == last_hash {
        std::thread::sleep(Duration::from_millis(500));
        continue;
      }
      last_hash = hash.clone();

      let created_at = now_rfc3339();
      if let Err(e) = db::insert_clipboard_text(
        &state.paths().db_path,
        &text,
        &hash,
        &created_at,
        state.config().max_clipboard_history,
      ) {
        warn!("Failed to insert clipboard: {}", e);
      }

      std::thread::sleep(Duration::from_millis(500));
    }

    info!("Clipboard monitor stopped");
  });
}

