use std::{ptr, slice};

use windows::Win32::{
  Foundation::{HGLOBAL, HANDLE},
  System::{
    DataExchange::{
      CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    },
    Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
  },
};

// https://learn.microsoft.com/windows/win32/dataxchg/standard-clipboard-formats
const CF_UNICODETEXT: u32 = 13;

#[link(name = "kernel32")]
extern "system" {
  fn GlobalFree(hmem: HGLOBAL) -> HGLOBAL;
}

pub fn get_clipboard_text() -> Option<String> {
  unsafe {
    if OpenClipboard(None).is_err() {
      return None;
    }

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
      fn drop(&mut self) {
        unsafe {
          let _ = CloseClipboard();
        }
      }
    }
    let _guard = ClipboardGuard;

    let handle: HANDLE = GetClipboardData(CF_UNICODETEXT).ok()?;
    let hglobal = HGLOBAL(handle.0);
    let locked = GlobalLock(hglobal);
    if locked.is_null() {
      return None;
    }

    struct LockGuard(HGLOBAL);
    impl Drop for LockGuard {
      fn drop(&mut self) {
        unsafe {
          let _ = GlobalUnlock(self.0);
        }
      }
    }
    let _lock_guard = LockGuard(hglobal);

    let mut len = 0usize;
    let wide_ptr = locked as *const u16;
    loop {
      let v = *wide_ptr.add(len);
      if v == 0 {
        break;
      }
      len += 1;
      if len > 1_000_000 {
        return None;
      }
    }

    let data = slice::from_raw_parts(wide_ptr, len);
    Some(String::from_utf16_lossy(data))
  }
}

pub fn set_clipboard_text(text: &str) -> Result<(), String> {
  unsafe {
    OpenClipboard(None).map_err(|_| "OpenClipboard failed".to_string())?;

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
      fn drop(&mut self) {
        unsafe {
          let _ = CloseClipboard();
        }
      }
    }
    let _guard = ClipboardGuard;

    EmptyClipboard().map_err(|_| "EmptyClipboard failed".to_string())?;

    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    let bytes = wide.len() * 2;

    let hglobal = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|_| "GlobalAlloc failed".to_string())?;

    let locked = GlobalLock(hglobal);
    if locked.is_null() {
      let _ = GlobalFree(hglobal);
      return Err("GlobalLock failed".to_string());
    }

    ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, locked as *mut u8, bytes);
    let _ = GlobalUnlock(hglobal);

    let set_result = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hglobal.0)));
    if set_result.is_err() {
      let _ = GlobalFree(hglobal);
      return Err("SetClipboardData failed".to_string());
    }

    Ok(())
  }
}
