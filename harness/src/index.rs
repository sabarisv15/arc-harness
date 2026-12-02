//! Port of harness/index.py: the local search index, SQLite FTS5 (BM25) first, optional embeddings to re-rank. The
//! database is the Python harness's own file and schema (docs, labels, fts + triggers), so either harness reads it.

use crate::sqlite::{Db, Val};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// Python's str.split()/re \s+ join: runs of whitespace become one space, ends stripped.
fn squash_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut sp = false;
    for c in s.chars() {
        if crate::pystr::isspace(c) {
            sp = true;
        } else {
            if sp && !out.is_empty() {
                out.push(' ');
            }
            sp = false;
            out.push(c);
        }
    }
    out
}

pub fn chunk_text(text: &str, size: usize, overlap: usize) -> Vec<String> {
    let t: Vec<char> = squash_ws(text).chars().collect();
    if t.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    let mut i = 0;
    while i < t.len() {
        out.push(t[i..(i + size).min(t.len())].iter().collect());
        i += size - overlap;
    }
    out
}

/// Python's \w (str.isalnum() or "_"), which leaves out combining marks such as Tamil vowel signs.
fn py_word(c: char) -> bool {
    use unicode_general_category::{get_general_category as gc, GeneralCategory as G};
    c == '_' || matches!(gc(c), G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter
        | G::DecimalNumber | G::LetterNumber | G::OtherNumber)
}

/// Runs of characters where `keep` holds (re.findall of a one-class pattern).
fn runs(q: &str, keep: impl Fn(char) -> bool) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    for c in q.chars() {
        if keep(c) {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The FTS5 query: every word of two or more characters, quoted, OR-ed (at most 12). Tamil vowel signs count as
/// word characters ([\w஀-௿]).
pub fn fts_query(q: &str) -> String {
    let words: Vec<String> = runs(q, |c| py_word(c) || ('\u{0B80}'..='\u{0BFF}').contains(&c)).into_iter()
        .filter(|w| w.chars().count() > 1).take(12).collect();
    words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(" OR ")
}

pub fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
                          4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21];
    let k: Vec<u32> = (0..64).map(|i| ((i as f64 + 1.0).sin().abs() * 4294967296.0) as u32).collect();
    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_le_bytes());
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk.chunks(4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]])).collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f2 = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f2.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0].iter().flat_map(|x| x.to_le_bytes()).map(|b| format!("{b:02x}")).collect()
}

pub struct Index {
    pub db_path: String,
    pub embed_url: String,
    pub embed_model: String,
    db: Mutex<Db>,
}

fn s(v: &Val) -> String {
    match v {
        Val::Text(t) => t.clone(),
        Val::Null => String::new(),
        other => other.to_json().to_string(),
    }
}

impl Index {
    pub fn open(db_path: &str, embed_url: &str, embed_model: &str) -> Result<Self, String> {
        if let Some(p) = Path::new(db_path).parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let db = Db::open(db_path)?;
        db.query("PRAGMA journal_mode=WAL", &[])?;
        db.exec_batch("CREATE TABLE IF NOT EXISTS labels(scope TEXT, doc TEXT, page INTEGER, label TEXT, PRIMARY KEY(scope, doc, page));
            CREATE TABLE IF NOT EXISTS docs(
            id INTEGER PRIMARY KEY, scope TEXT, doc TEXT, page INTEGER, chunk INTEGER, text TEXT, hash TEXT, emb BLOB,
            src TEXT, label TEXT);")?;
        // an index made before 2026-11-10 gets the src / label columns
        let cols: Vec<String> = db.query("PRAGMA table_info(docs)", &[])?.iter().map(|r| s(&r[1])).collect();
        for col in ["src", "label"] {
            if !cols.iter().any(|c| c == col) {
                db.exec_batch(&format!("ALTER TABLE docs ADD COLUMN {col} TEXT"))?;
            }
        }
        db.exec_batch("CREATE INDEX IF NOT EXISTS docs_scope ON docs(scope, doc);
            CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(text, scope UNINDEXED, doc UNINDEXED, page UNINDEXED, chunk UNINDEXED, content='docs', content_rowid='id', tokenize='unicode61 remove_diacritics 0');
            CREATE TRIGGER IF NOT EXISTS docs_ai AFTER INSERT ON docs BEGIN
            INSERT INTO fts(rowid, text, scope, doc, page, chunk) VALUES (new.id, new.text, new.scope, new.doc, new.page, new.chunk); END;
            CREATE TRIGGER IF NOT EXISTS docs_ad AFTER DELETE ON docs BEGIN
            INSERT INTO fts(fts, rowid, text, scope, doc, page, chunk) VALUES('delete', old.id, old.text, old.scope, old.doc, old.page, old.chunk); END;")?;
        Ok(Self { db_path: db_path.into(), embed_url: embed_url.into(), embed_model: embed_model.into(), db: Mutex::new(db) })
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Db> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// pages: page texts (index = page-1); labels: printed page numbers; src: the file's content hash. replace removes
    /// the earlier rows of this file and rows of that name whose source is unknown. Returns the number of chunks.
    pub fn add_document(&self, scope: &str, doc: &str, pages: &[String], replace: bool, labels: Option<&[String]>, src: &str) -> Result<usize, String> {
        let db = self.db();
        if replace {
            Self::delete(&db, scope, doc, Some(src))?;
        }
        let use_labels = labels.is_some_and(|l| !l.is_empty() && l.len() == pages.len());
        let mut rows = vec![];
        for (pi, ptxt) in pages.iter().enumerate() {
            let lab: Val = if use_labels { labels.unwrap()[pi].clone().into() } else { Val::Null };
            for (ci, ch) in chunk_text(ptxt, 900, 150).into_iter().enumerate() {
                let h = md5_hex(ch.as_bytes());
                rows.push(vec![scope.into(), doc.into(), (pi + 1).into(), ci.into(), ch.into(), h.into(), Val::Null, src.into(), lab.clone()]);
            }
        }
        db.execute_many("INSERT INTO docs(scope, doc, page, chunk, text, hash, emb, src, label) VALUES (?,?,?,?,?,?,?,?,?)", &rows)?;
        Ok(rows.len())
    }

    /// src None: every file of that name; otherwise that file's rows and the rows of unknown source.
    fn delete(db: &Db, scope: &str, doc: &str, src: Option<&str>) -> Result<(), String> {
        match src {
            None => db.execute("DELETE FROM docs WHERE scope=? AND doc=?", &[scope.into(), doc.into()])?,
            Some(s) => db.execute("DELETE FROM docs WHERE scope=? AND doc=? AND COALESCE(src,'') IN (?, '')", &[scope.into(), doc.into(), s.into()])?,
        };
        db.execute("DELETE FROM labels WHERE scope=? AND doc=?", &[scope.into(), doc.into()])?;
        Ok(())
    }

    pub fn remove_document(&self, scope: &str, doc: &str, src: Option<&str>) -> Result<(), String> {
        let db = self.db();
        match src.filter(|s| !s.is_empty()) {
            Some(s) => {
                db.execute("DELETE FROM docs WHERE scope=? AND doc=? AND src=?", &[scope.into(), doc.into(), s.into()])?;
            }
            None => Self::delete(&db, scope, doc, None)?,
        }
        Ok(())
    }

    pub fn has_document(&self, scope: &str, doc: &str, src: &str) -> bool {
        self.db().query("SELECT 1 FROM docs WHERE scope=? AND doc=? AND src=? LIMIT 1", &[scope.into(), doc.into(), src.into()])
            .is_ok_and(|r| !r.is_empty())
    }

    /// (name, chunks) per indexed file; two files with one name are two entries.
    pub fn list_documents(&self, scope: &str) -> Vec<(String, i64)> {
        self.db().query("SELECT doc, COUNT(*) FROM docs WHERE scope=? GROUP BY doc, COALESCE(src,'') ORDER BY doc, COALESCE(src,'')",
                        &[scope.into()]).unwrap_or_default().iter().map(|r| (s(&r[0]), r[1].as_i64().unwrap_or(0))).collect()
    }

    /// BM25 search; LIKE on the longest words when FTS finds nothing; embedding re-rank when configured.
    pub async fn search(&self, scope: &str, query: &str, k: usize, use_embeddings: bool) -> Vec<Map<String, Value>> {
        let q = fts_query(query);
        if q.is_empty() {
            return vec![];
        }
        let mut rows = self.search_rows(scope, query, &q, k);
        if use_embeddings && !self.embed_url.is_empty() && !rows.is_empty() {
            if let Some(qv) = self.embed(&[query.to_string()]).await.and_then(|v| v.into_iter().next()) {
                let db = self.db();
                for r in rows.iter_mut() {
                    let id = r["id"].as_i64().unwrap_or(0);
                    let ev: Option<Vec<f64>> = db.query("SELECT emb FROM docs WHERE id=?", &[id.into()]).ok()
                        .and_then(|x| x.into_iter().next()).and_then(|row| match &row[0] {
                            Val::Blob(b) => serde_json::from_slice(b).ok(),
                            Val::Text(t) => serde_json::from_str(t).ok(),
                            _ => None,
                        });
                    r.insert("cos".into(), json!(ev.map(|e| cos(&qv, &e)).unwrap_or(0.0)));
                }
                rows.sort_by(|a, b| {
                    let (ca, cb) = (a["cos"].as_f64().unwrap_or(0.0), b["cos"].as_f64().unwrap_or(0.0));
                    cb.partial_cmp(&ca).unwrap_or(std::cmp::Ordering::Equal)
                        .then(a["bm25"].as_f64().unwrap_or(0.0).partial_cmp(&b["bm25"].as_f64().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal))
                });
            }
        }
        rows.truncate(k);
        let db = self.db();
        for r in rows.iter_mut() {
            if r["src"].is_null() {
                r.insert("src".into(), json!(""));
            }
            if r["label"].is_null() {
                let mut lab = None;
                if r["src"].as_str() == Some("") {
                    lab = db.query("SELECT label FROM labels WHERE scope=? AND doc=? AND page=?",
                                   &[scope.into(), r["doc"].as_str().unwrap_or("").into(), r["page"].as_i64().unwrap_or(0).into()])
                        .ok().and_then(|x| x.into_iter().next()).map(|row| row[0].to_json());
                }
                r.insert("label".into(), lab.unwrap_or_else(|| json!(r["page"].as_i64().unwrap_or(0).to_string())));
            }
        }
        rows
    }

    fn search_rows(&self, scope: &str, query: &str, q: &str, k: usize) -> Vec<Map<String, Value>> {
        const KEYS: [&str; 8] = ["id", "doc", "page", "chunk", "text", "src", "label", "bm25"];
        let to_map = |r: Vec<Val>| -> Map<String, Value> { KEYS.iter().zip(r).map(|(k, v)| (k.to_string(), v.to_json())).collect() };
        let db = self.db();
        let mut rows: Vec<Map<String, Value>> = db.query(
            "SELECT d.id, d.doc, d.page, d.chunk, d.text, d.src, d.label, bm25(fts) AS score FROM fts JOIN docs d ON d.id = fts.rowid \
             WHERE fts MATCH ? AND d.scope=? ORDER BY score LIMIT ?", &[q.into(), scope.into(), ((k * 4).max(20)).into()])
            .unwrap_or_default().into_iter().map(to_map).collect();
        if rows.is_empty() {
            // fallback: substring LIKE on the longest query words of 3+ characters (Tamil, typos)
            let mut words = runs(query, |c| py_word(c) || ('\u{0B80}'..='\u{0BFF}').contains(&c));
            words.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
            for w in words.into_iter().filter(|w| w.chars().count() >= 3).take(2) {
                let esc = w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
                rows.extend(db.query("SELECT id, doc, page, chunk, text, src, label, 0.0 FROM docs WHERE scope=? AND text LIKE ? ESCAPE '\\' LIMIT ?",
                                     &[scope.into(), format!("%{esc}%").into(), k.into()]).unwrap_or_default().into_iter().map(to_map));
                if !rows.is_empty() {
                    break;
                }
            }
        }
        rows
    }

    async fn embed(&self, texts: &[String]) -> Option<Vec<Vec<f64>>> {
        if self.embed_url.is_empty() {
            return None;
        }
        static C: OnceLock<reqwest::Client> = OnceLock::new();
        let c = C.get_or_init(|| reqwest::Client::builder().timeout(std::time::Duration::from_secs(120)).build().unwrap());
        let u = crate::pyurl::urlsplit(&self.embed_url);
        let path = { let p = u.path.trim_end_matches('/'); if p.is_empty() { "/v1".to_string() } else { p.to_string() } };
        let url = format!("http://{}:{}{path}/embeddings", u.hostname().unwrap_or_default(), u.port().unwrap_or(80));
        let r = c.post(url).json(&json!({"model": self.embed_model, "input": texts})).send().await.ok()?;
        let v: Value = r.json().await.ok()?;
        Some(v.get("data")?.as_array()?.iter().filter_map(|d| serde_json::from_value(d.get("embedding")?.clone()).ok()).collect())
    }

    /// Embed the rows of one file that have none yet (32 per request; stops at the first failed request).
    pub async fn embed_missing(&self, scope: &str, doc: &str) {
        let rows: Vec<(i64, String)> = self.db().query("SELECT id, text FROM docs WHERE scope=? AND doc=? AND emb IS NULL", &[scope.into(), doc.into()])
            .unwrap_or_default().into_iter().map(|r| (r[0].as_i64().unwrap_or(0), s(&r[1]))).collect();
        for batch in rows.chunks(32) {
            let Some(vecs) = self.embed(&batch.iter().map(|x| x.1.clone()).collect::<Vec<_>>()).await else { return };
            if vecs.is_empty() {
                return;
            }
            let db = self.db();
            for ((rid, _), v) in batch.iter().zip(vecs) {
                let _ = db.execute("UPDATE docs SET emb=? WHERE id=?", &[Val::Blob(crate::llm::py_dumps(&json!(v)).into_bytes()), (*rid).into()]);
            }
        }
    }
}

pub fn cos(a: &[f64], b: &[f64]) -> f64 {
    let num: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let da = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let db = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    num / (if da == 0.0 { 1.0 } else { da } * if db == 0.0 { 1.0 } else { db })
}

