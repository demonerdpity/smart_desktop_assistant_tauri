use std::{
  error::Error,
  ffi::{c_char, c_int, c_uchar, c_void, CString},
  fmt,
  path::Path,
  ptr,
};

use serde::Serialize;

#[derive(Debug, Clone)]
pub struct DbError {
  pub code: i32,
  pub message: String,
}

impl fmt::Display for DbError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "SQLite error {}: {}", self.code, self.message)
  }
}

impl Error for DbError {}

#[derive(Debug, Clone, Serialize)]
pub struct ClipboardEntry {
  pub id: i64,
  pub content: String,
  pub created_at: String,
  pub is_pinned: i32,
}

#[allow(non_camel_case_types)]
enum sqlite3 {}
#[allow(non_camel_case_types)]
enum sqlite3_stmt {}

const SQLITE_TRANSIENT: *const c_void = (-1isize) as *const c_void;

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;

#[link(name = "winsqlite3")]
extern "C" {
  fn sqlite3_open16(filename: *const c_void, pp_db: *mut *mut sqlite3) -> c_int;
  fn sqlite3_close(db: *mut sqlite3) -> c_int;
  fn sqlite3_errmsg(db: *mut sqlite3) -> *const c_char;
  fn sqlite3_exec(
    db: *mut sqlite3,
    sql: *const c_char,
    callback: Option<
      unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int,
    >,
    arg: *mut c_void,
    errmsg: *mut *mut c_char,
  ) -> c_int;
  fn sqlite3_free(ptr: *mut c_void);
  fn sqlite3_prepare_v2(
    db: *mut sqlite3,
    sql: *const c_char,
    n_byte: c_int,
    pp_stmt: *mut *mut sqlite3_stmt,
    pz_tail: *mut *const c_char,
  ) -> c_int;
  fn sqlite3_step(stmt: *mut sqlite3_stmt) -> c_int;
  fn sqlite3_finalize(stmt: *mut sqlite3_stmt) -> c_int;
  fn sqlite3_bind_int(stmt: *mut sqlite3_stmt, idx: c_int, value: c_int) -> c_int;
  fn sqlite3_bind_text(
    stmt: *mut sqlite3_stmt,
    idx: c_int,
    value: *const c_char,
    n: c_int,
    destructor: *const c_void,
  ) -> c_int;
  fn sqlite3_column_int(stmt: *mut sqlite3_stmt, idx: c_int) -> c_int;
  fn sqlite3_column_text(stmt: *mut sqlite3_stmt, idx: c_int) -> *const c_uchar;
  fn sqlite3_column_bytes(stmt: *mut sqlite3_stmt, idx: c_int) -> c_int;
  fn sqlite3_changes(db: *mut sqlite3) -> c_int;
}

fn to_wide_null_terminated(s: &std::ffi::OsStr) -> Vec<u16> {
  use std::os::windows::ffi::OsStrExt;
  s.encode_wide().chain(std::iter::once(0)).collect()
}

unsafe fn sqlite_err(db: *mut sqlite3, code: c_int) -> DbError {
  if db.is_null() {
    return DbError {
      code: code as i32,
      message: "sqlite db handle is null".to_string(),
    };
  }
  let msg_ptr = sqlite3_errmsg(db);
  if msg_ptr.is_null() {
    return DbError {
      code: code as i32,
      message: "unknown sqlite error".to_string(),
    };
  }
  let msg = std::ffi::CStr::from_ptr(msg_ptr).to_string_lossy().to_string();
  DbError {
    code: code as i32,
    message: msg,
  }
}

fn open_db(db_path: &Path) -> Result<*mut sqlite3, DbError> {
  let mut db: *mut sqlite3 = ptr::null_mut();
  let wide = to_wide_null_terminated(db_path.as_os_str());
  let rc = unsafe { sqlite3_open16(wide.as_ptr() as *const c_void, &mut db) };
  if rc != SQLITE_OK {
    let err = unsafe { sqlite_err(db, rc) };
    if !db.is_null() {
      unsafe {
        let _ = sqlite3_close(db);
      }
    }
    return Err(err);
  }
  Ok(db)
}

fn exec(db: *mut sqlite3, sql: &str) -> Result<(), DbError> {
  let c_sql = CString::new(sql).map_err(|_| DbError {
    code: -1,
    message: "sql contains null byte".to_string(),
  })?;
  let mut errmsg: *mut c_char = ptr::null_mut();
  let rc = unsafe { sqlite3_exec(db, c_sql.as_ptr(), None, ptr::null_mut(), &mut errmsg) };
  if rc != SQLITE_OK {
    let message = if !errmsg.is_null() {
      let msg = unsafe { std::ffi::CStr::from_ptr(errmsg) }
        .to_string_lossy()
        .to_string();
      unsafe { sqlite3_free(errmsg as *mut c_void) };
      msg
    } else {
      unsafe { sqlite_err(db, rc) }.message
    };
    return Err(DbError {
      code: rc as i32,
      message,
    });
  }
  Ok(())
}

fn prepare(db: *mut sqlite3, sql: &str) -> Result<*mut sqlite3_stmt, DbError> {
  let c_sql = CString::new(sql).map_err(|_| DbError {
    code: -1,
    message: "sql contains null byte".to_string(),
  })?;
  let mut stmt: *mut sqlite3_stmt = ptr::null_mut();
  let rc = unsafe { sqlite3_prepare_v2(db, c_sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) };
  if rc != SQLITE_OK {
    return Err(unsafe { sqlite_err(db, rc) });
  }
  Ok(stmt)
}

fn step_done(db: *mut sqlite3, stmt: *mut sqlite3_stmt) -> Result<(), DbError> {
  let rc = unsafe { sqlite3_step(stmt) };
  if rc != SQLITE_DONE {
    return Err(unsafe { sqlite_err(db, rc) });
  }
  Ok(())
}

fn read_text_column(stmt: *mut sqlite3_stmt, idx: c_int) -> String {
  let ptr = unsafe { sqlite3_column_text(stmt, idx) };
  if ptr.is_null() {
    return String::new();
  }
  let len = unsafe { sqlite3_column_bytes(stmt, idx) };
  if len <= 0 {
    return String::new();
  }
  let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
  String::from_utf8_lossy(bytes).to_string()
}

pub fn init_db(db_path: &Path) -> Result<(), DbError> {
  if let Some(parent) = db_path.parent() {
    let _ = std::fs::create_dir_all(parent);
  }

  let db = open_db(db_path)?;
  let result = (|| {
    exec(db, "PRAGMA journal_mode=WAL;")?;
    exec(db, "PRAGMA synchronous=NORMAL;")?;
    exec(
      db,
      r#"
      CREATE TABLE IF NOT EXISTS clipboard_history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        content TEXT NOT NULL,
        content_hash TEXT UNIQUE,
        created_at TEXT,
        is_pinned INTEGER DEFAULT 0
      );
      "#,
    )?;
    Ok(())
  })();

  unsafe {
    let _ = sqlite3_close(db);
  }

  result
}

pub fn insert_clipboard_text(
  db_path: &Path,
  content: &str,
  content_hash: &str,
  created_at: &str,
  max_history: u32,
) -> Result<bool, DbError> {
  let db = open_db(db_path)?;

  let result = (|| {
    let stmt = prepare(
      db,
      "INSERT OR IGNORE INTO clipboard_history (content, content_hash, created_at) VALUES (?, ?, ?);",
    )?;
    let inserted = (|| {
      let c1 = CString::new(content).map_err(|_| DbError {
        code: -1,
        message: "content contains null byte".to_string(),
      })?;
      let c2 = CString::new(content_hash).map_err(|_| DbError {
        code: -1,
        message: "content_hash contains null byte".to_string(),
      })?;
      let c3 = CString::new(created_at).map_err(|_| DbError {
        code: -1,
        message: "created_at contains null byte".to_string(),
      })?;

      let rc = unsafe { sqlite3_bind_text(stmt, 1, c1.as_ptr(), -1, SQLITE_TRANSIENT) };
      if rc != SQLITE_OK {
        return Err(unsafe { sqlite_err(db, rc) });
      }
      let rc = unsafe { sqlite3_bind_text(stmt, 2, c2.as_ptr(), -1, SQLITE_TRANSIENT) };
      if rc != SQLITE_OK {
        return Err(unsafe { sqlite_err(db, rc) });
      }
      let rc = unsafe { sqlite3_bind_text(stmt, 3, c3.as_ptr(), -1, SQLITE_TRANSIENT) };
      if rc != SQLITE_OK {
        return Err(unsafe { sqlite_err(db, rc) });
      }

      step_done(db, stmt)?;
      let changes = unsafe { sqlite3_changes(db) };
      Ok(changes > 0)
    })();
    unsafe {
      let _ = sqlite3_finalize(stmt);
    }

    let inserted = inserted?;
    if inserted {
      enforce_limit(db, max_history)?;
    }
    Ok(inserted)
  })();

  unsafe {
    let _ = sqlite3_close(db);
  }

  result
}

fn enforce_limit(db: *mut sqlite3, max_history: u32) -> Result<(), DbError> {
  let stmt = prepare(db, "SELECT COUNT(*) FROM clipboard_history;")?;
  let total = (|| {
    let rc = unsafe { sqlite3_step(stmt) };
    if rc != SQLITE_ROW {
      return Err(unsafe { sqlite_err(db, rc) });
    }
    let count = unsafe { sqlite3_column_int(stmt, 0) };
    Ok(count)
  })();
  unsafe {
    let _ = sqlite3_finalize(stmt);
  }
  let total = total?;
  if total <= max_history as i32 {
    return Ok(());
  }

  let to_delete = total - max_history as i32;
  let stmt = prepare(
    db,
    "DELETE FROM clipboard_history WHERE id IN (SELECT id FROM clipboard_history WHERE is_pinned = 0 ORDER BY id ASC LIMIT ?);",
  )?;
  let result = (|| {
    let rc = unsafe { sqlite3_bind_int(stmt, 1, to_delete) };
    if rc != SQLITE_OK {
      return Err(unsafe { sqlite_err(db, rc) });
    }
    step_done(db, stmt)?;
    Ok(())
  })();
  unsafe {
    let _ = sqlite3_finalize(stmt);
  }
  result
}

pub fn fetch_clipboard_history(db_path: &Path, limit: u32) -> Result<Vec<ClipboardEntry>, DbError> {
  let db = open_db(db_path)?;
  let result = (|| {
    let stmt = prepare(
      db,
      "SELECT id, content, created_at, is_pinned FROM clipboard_history ORDER BY id DESC LIMIT ?;",
    )?;

    let mut items = Vec::new();
    let rc = unsafe { sqlite3_bind_int(stmt, 1, limit as i32) };
    if rc != SQLITE_OK {
      unsafe { sqlite3_finalize(stmt) };
      return Err(unsafe { sqlite_err(db, rc) });
    }

    loop {
      let rc = unsafe { sqlite3_step(stmt) };
      if rc == SQLITE_DONE {
        break;
      }
      if rc != SQLITE_ROW {
        unsafe { sqlite3_finalize(stmt) };
        return Err(unsafe { sqlite_err(db, rc) });
      }

      let id = unsafe { sqlite3_column_int(stmt, 0) } as i64;
      let content = read_text_column(stmt, 1);
      let created_at = read_text_column(stmt, 2);
      let is_pinned = unsafe { sqlite3_column_int(stmt, 3) };

      items.push(ClipboardEntry {
        id,
        content,
        created_at,
        is_pinned,
      });
    }

    unsafe { sqlite3_finalize(stmt) };
    Ok(items)
  })();

  unsafe {
    let _ = sqlite3_close(db);
  }

  result
}
