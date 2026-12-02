//! SQLite for the index and the queue, loaded at run time: this laptop has no C compiler, so SQLite cannot be built
//! into the binary. Windows 10/11 ship winsqlite3.dll (3.53, FTS5 included: the index needs FTS5 + bm25); Linux has
//! libsqlite3.so.0. ARCNAVE_SQLITE_LIB names another library. The databases are the Python harness's own files
//! (Python's sqlite3 module opens them the same way), so both can read what the other wrote.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Val {
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Val::Int(i) => Some(*i),
            Val::Real(f) => Some(*f as i64),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Val::Int(i) => Some(*i as f64),
            Val::Real(f) => Some(*f),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Val::Text(s) => Some(s),
            _ => None,
        }
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Val::Null)
    }
    /// The value as JSON (blobs as UTF-8 text, lossy).
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Val::Null => serde_json::Value::Null,
            Val::Int(i) => serde_json::json!(i),
            Val::Real(f) => serde_json::json!(f),
            Val::Text(s) => serde_json::json!(s),
            Val::Blob(b) => serde_json::json!(String::from_utf8_lossy(b)),
        }
    }
}

impl From<i64> for Val {
    fn from(v: i64) -> Self {
        Val::Int(v)
    }
}
impl From<usize> for Val {
    fn from(v: usize) -> Self {
        Val::Int(v as i64)
    }
}
impl From<f64> for Val {
    fn from(v: f64) -> Self {
        Val::Real(v)
    }
}
impl From<&str> for Val {
    fn from(v: &str) -> Self {
        Val::Text(v.into())
    }
}
impl From<String> for Val {
    fn from(v: String) -> Self {
        Val::Text(v)
    }
}
impl<T: Into<Val>> From<Option<T>> for Val {
    fn from(v: Option<T>) -> Self {
        v.map(Into::into).unwrap_or(Val::Null)
    }
}

type OpenV2 = unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type Db1 = unsafe extern "C" fn(*mut c_void) -> c_int;
type ErrMsg = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type Prepare = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
type BindI64 = unsafe extern "C" fn(*mut c_void, c_int, i64) -> c_int;
type BindF64 = unsafe extern "C" fn(*mut c_void, c_int, f64) -> c_int;
type BindPtr = unsafe extern "C" fn(*mut c_void, c_int, *const c_void, c_int, isize) -> c_int;
type BindNull = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type ColI = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type ColI64 = unsafe extern "C" fn(*mut c_void, c_int) -> i64;
type ColF64 = unsafe extern "C" fn(*mut c_void, c_int) -> f64;
type ColPtr = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_void;
type RowId = unsafe extern "C" fn(*mut c_void) -> i64;
type BusyTimeout = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type LibVersion = unsafe extern "C" fn() -> *const c_char;

struct Api {
    open_v2: OpenV2,
    close_v2: Db1,
    errmsg: ErrMsg,
    prepare_v2: Prepare,
    bind_int64: BindI64,
    bind_double: BindF64,
    bind_text: BindPtr,
    bind_blob: BindPtr,
    bind_null: BindNull,
    step: Db1,
    reset: Db1,
    finalize: Db1,
    column_count: Db1,
    column_type: ColI,
    column_int64: ColI64,
    column_double: ColF64,
    column_text: ColPtr,
    column_blob: ColPtr,
    column_bytes: ColI,
    changes: Db1,
    last_insert_rowid: RowId,
    busy_timeout: BusyTimeout,
    libversion: LibVersion,
}

// the library stays loaded for the life of the process; its functions are plain C entry points
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_TRANSIENT: isize = -1;
const OPEN_FLAGS: c_int = 0x02 | 0x04 | 0x00010000; // READWRITE | CREATE | FULLMUTEX

type SymLoader = Box<dyn Fn(&str) -> Option<*const c_void>>;

#[cfg(windows)]
fn load(name: &str) -> Option<SymLoader> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    let w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe { LoadLibraryW(w.as_ptr()) };
    if h.is_null() {
        return None;
    }
    let h = h as usize;
    Some(Box::new(move |sym: &str| {
        let c = CString::new(sym).ok()?;
        let p = unsafe { GetProcAddress(h as _, c.as_ptr() as *const u8) };
        p.map(|f| f as *const c_void)
    }))
}

#[cfg(unix)]
fn load(name: &str) -> Option<SymLoader> {
    let c = CString::new(name).ok()?;
    let h = unsafe { libc::dlopen(c.as_ptr(), libc::RTLD_NOW) };
    if h.is_null() {
        return None;
    }
    let h = h as usize;
    Some(Box::new(move |sym: &str| {
        let c = CString::new(sym).ok()?;
        let p = unsafe { libc::dlsym(h as *mut c_void, c.as_ptr()) };
        (!p.is_null()).then_some(p as *const c_void)
    }))
}

fn candidates() -> Vec<String> {
    let mut v = vec![];
    if let Ok(p) = std::env::var("ARCNAVE_SQLITE_LIB") {
        v.push(p);
    }
    if cfg!(windows) {
        if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("sqlite3.dll"))) {
            v.push(d.display().to_string());
        }
        v.extend(["winsqlite3.dll".to_string(), "sqlite3.dll".to_string()]);
    } else {
        v.extend(["libsqlite3.so.0", "libsqlite3.so", "libsqlite3.dylib"].map(String::from));
    }
    v
}

#[allow(clippy::missing_transmute_annotations)]
fn api() -> Result<&'static Api, String> {
    static A: OnceLock<Result<Api, String>> = OnceLock::new();
    A.get_or_init(|| {
        for name in candidates() {
            let Some(sym) = load(&name) else { continue };
            macro_rules! f {
                ($n:literal) => {
                    match sym($n) {
                        Some(p) => unsafe { std::mem::transmute::<*const c_void, _>(p) },
                        None => continue,
                    }
                };
            }
            return Ok(Api {
                open_v2: f!("sqlite3_open_v2"), close_v2: f!("sqlite3_close_v2"), errmsg: f!("sqlite3_errmsg"),
                prepare_v2: f!("sqlite3_prepare_v2"), bind_int64: f!("sqlite3_bind_int64"), bind_double: f!("sqlite3_bind_double"),
                bind_text: f!("sqlite3_bind_text"), bind_blob: f!("sqlite3_bind_blob"), bind_null: f!("sqlite3_bind_null"),
                step: f!("sqlite3_step"), reset: f!("sqlite3_reset"), finalize: f!("sqlite3_finalize"),
                column_count: f!("sqlite3_column_count"), column_type: f!("sqlite3_column_type"),
                column_int64: f!("sqlite3_column_int64"), column_double: f!("sqlite3_column_double"),
                column_text: f!("sqlite3_column_text"), column_blob: f!("sqlite3_column_blob"), column_bytes: f!("sqlite3_column_bytes"),
                changes: f!("sqlite3_changes"), last_insert_rowid: f!("sqlite3_last_insert_rowid"),
                busy_timeout: f!("sqlite3_busy_timeout"), libversion: f!("sqlite3_libversion"),
            });
        }
        Err(format!("no SQLite library could be loaded (tried {})", candidates().join(", ")))
    }).as_ref().map_err(|e| e.clone())
}

/// The loaded library's version ("3.53.4").
pub fn version() -> Result<String, String> {
    let a = api()?;
    Ok(unsafe { CStr::from_ptr((a.libversion)()) }.to_string_lossy().into_owned())
}

/// One connection. Not shared between threads without a lock (the callers keep it behind a Mutex, as Python's
/// Index did with its RLock).
pub struct Db {
    h: *mut c_void,
    api: &'static Api,
}

unsafe impl Send for Db {}

impl Drop for Db {
    fn drop(&mut self) {
        unsafe { (self.api.close_v2)(self.h) };
    }
}

pub type Row = Vec<Val>;

impl Db {
    /// Open (create) a database file; busy timeout 5 s, as Python's sqlite3.connect.
    pub fn open(path: &str) -> Result<Self, String> {
        let api = api()?;
        let c = CString::new(path).map_err(|e| e.to_string())?;
        let mut h: *mut c_void = std::ptr::null_mut();
        let rc = unsafe { (api.open_v2)(c.as_ptr(), &mut h, OPEN_FLAGS, std::ptr::null()) };
        let db = Db { h, api };
        if rc != 0 {
            return Err(format!("sqlite3.OperationalError: unable to open database file {path}: {}", db.err()));
        }
        unsafe { (api.busy_timeout)(h, 5000) };
        Ok(db)
    }

    fn err(&self) -> String {
        if self.h.is_null() {
            return "out of memory".into();
        }
        unsafe { CStr::from_ptr((self.api.errmsg)(self.h)) }.to_string_lossy().into_owned()
    }

    /// Run one or more statements without parameters.
    pub fn exec_batch(&self, sql: &str) -> Result<(), String> {
        let mut rest = sql.to_string();
        loop {
            let t = rest.trim();
            if t.is_empty() {
                return Ok(());
            }
            let (_, tail) = self.run(t, &[], false)?;
            rest = tail;
        }
    }

    /// Run one statement; returns the rows it produced (empty for a write).
    pub fn query(&self, sql: &str, params: &[Val]) -> Result<Vec<Row>, String> {
        self.run(sql, params, true).map(|r| r.0)
    }

    /// Run one write; returns the number of rows changed.
    pub fn execute(&self, sql: &str, params: &[Val]) -> Result<i64, String> {
        self.run(sql, params, false)?;
        Ok(unsafe { (self.api.changes)(self.h) } as i64)
    }

    pub fn last_insert_rowid(&self) -> i64 {
        unsafe { (self.api.last_insert_rowid)(self.h) }
    }

    /// Run `sql` once per parameter row inside one transaction (Python executemany + commit).
    pub fn execute_many(&self, sql: &str, rows: &[Vec<Val>]) -> Result<(), String> {
        self.exec_batch("BEGIN")?;
        let r = (|| -> Result<(), String> {
            let st = self.prepare(sql)?;
            for p in rows {
                st.bind_all(p)?;
                st.step_all(false)?;
                unsafe { (self.api.reset)(st.h) };
            }
            Ok(())
        })();
        match r {
            Ok(_) => self.exec_batch("COMMIT"),
            Err(e) => {
                let _ = self.exec_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    fn prepare(&self, sql: &str) -> Result<Stmt<'_>, String> {
        self.prepare_tail(sql).map(|x| x.0)
    }

    fn prepare_tail(&self, sql: &str) -> Result<(Stmt<'_>, String), String> {
        let c = CString::new(sql).map_err(|e| e.to_string())?;
        let mut st: *mut c_void = std::ptr::null_mut();
        let mut tail: *const c_char = std::ptr::null();
        let rc = unsafe { (self.api.prepare_v2)(self.h, c.as_ptr(), -1, &mut st, &mut tail) };
        if rc != 0 {
            return Err(format!("sqlite3.OperationalError: {}", self.err()));
        }
        let rest = if tail.is_null() { String::new() } else { unsafe { CStr::from_ptr(tail) }.to_string_lossy().into_owned() };
        Ok((Stmt { h: st, db: self }, rest))
    }

    fn run(&self, sql: &str, params: &[Val], rows: bool) -> Result<(Vec<Row>, String), String> {
        let (st, tail) = self.prepare_tail(sql)?;
        if st.h.is_null() {
            return Ok((vec![], tail)); // only a comment or whitespace
        }
        st.bind_all(params)?;
        Ok((st.step_all(rows)?, tail))
    }
}

struct Stmt<'a> {
    h: *mut c_void,
    db: &'a Db,
}

impl Drop for Stmt<'_> {
    fn drop(&mut self) {
        if !self.h.is_null() {
            unsafe { (self.db.api.finalize)(self.h) };
        }
    }
}

impl Stmt<'_> {
    fn bind_all(&self, params: &[Val]) -> Result<(), String> {
        let a = self.db.api;
        for (i, p) in params.iter().enumerate() {
            let i = (i + 1) as c_int;
            let rc = unsafe {
                match p {
                    Val::Null => (a.bind_null)(self.h, i),
                    Val::Int(v) => (a.bind_int64)(self.h, i, *v),
                    Val::Real(v) => (a.bind_double)(self.h, i, *v),
                    Val::Text(s) => {
                        let len = c_int::try_from(s.len()).map_err(|_| "sqlite3.DataError: text parameter too large".to_string())?;
                        (a.bind_text)(self.h, i, s.as_ptr() as *const c_void, len, SQLITE_TRANSIENT)
                    }
                    Val::Blob(b) => {
                        let len = c_int::try_from(b.len()).map_err(|_| "sqlite3.DataError: blob parameter too large".to_string())?;
                        (a.bind_blob)(self.h, i, b.as_ptr() as *const c_void, len, SQLITE_TRANSIENT)
                    }
                }
            };
            if rc != 0 {
                return Err(format!("sqlite3.InterfaceError: binding parameter {i}: {}", self.db.err()));
            }
        }
        Ok(())
    }

    fn step_all(&self, collect: bool) -> Result<Vec<Row>, String> {
        let a = self.db.api;
        let mut out = vec![];
        loop {
            let rc = unsafe { (a.step)(self.h) };
            if rc == SQLITE_DONE {
                return Ok(out);
            }
            if rc != SQLITE_ROW {
                return Err(format!("sqlite3.OperationalError: {}", self.db.err()));
            }
            if !collect {
                continue;
            }
            let n = unsafe { (a.column_count)(self.h) };
            let mut row = Vec::with_capacity(n as usize);
            for c in 0..n {
                let v = unsafe {
                    match (a.column_type)(self.h, c) {
                        1 => Val::Int((a.column_int64)(self.h, c)),
                        2 => Val::Real((a.column_double)(self.h, c)),
                        3 => {
                            let p = (a.column_text)(self.h, c) as *const u8;
                            let len = (a.column_bytes)(self.h, c) as usize;
                            Val::Text(if p.is_null() { String::new() } else {
                                String::from_utf8_lossy(std::slice::from_raw_parts(p, len)).into_owned()
                            })
                        }
                        4 => {
                            let p = (a.column_blob)(self.h, c) as *const u8;
                            let len = (a.column_bytes)(self.h, c) as usize;
                            Val::Blob(if p.is_null() { vec![] } else { std::slice::from_raw_parts(p, len).to_vec() })
                        }
                        _ => Val::Null,
                    }
                };
                row.push(v);
            }
            out.push(row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_with_fts5_loads_and_round_trips() {
        let v = version().expect("an SQLite library");
        assert!(v.starts_with('3'), "{v}");
        let db = Db::open(":memory:").unwrap();
        db.exec_batch("CREATE TABLE t(a INTEGER, b TEXT, c REAL, d BLOB); CREATE VIRTUAL TABLE f USING fts5(x, tokenize='unicode61 remove_diacritics 0');").unwrap();
        db.execute_many("INSERT INTO t VALUES (?,?,?,?)", &[vec![1i64.into(), "ஒளிச்சேர்க்கை".into(), 2.5f64.into(), Val::Blob(vec![0, 1])],
                                                            vec![2i64.into(), Val::Null, Val::Null, Val::Null]]).unwrap();
        let rows = db.query("SELECT a, b, c, d FROM t ORDER BY a", &[]).unwrap();
        assert_eq!(rows[0], vec![Val::Int(1), Val::Text("ஒளிச்சேர்க்கை".into()), Val::Real(2.5), Val::Blob(vec![0, 1])]);
        assert_eq!(rows[1][1], Val::Null);
        db.execute("INSERT INTO f(x) VALUES (?)", &["plants make food from sunlight".into()]).unwrap();
        let r = db.query("SELECT bm25(f) FROM f WHERE f MATCH ?", &["\"sunlight\"".into()]).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(db.execute("UPDATE t SET b='x' WHERE a=?", &[2i64.into()]).unwrap(), 1);
        assert!(db.query("SELECT nope FROM t", &[]).unwrap_err().contains("no such column"));
    }
}
