//! Item 71: privacy controls on the ArcMate store: a memory on/off toggle, "forget this" (delete matching memories
//! and wiki pages), delete all memory, and a data-retention window that purges old messages, mail, trace,
//! diagnostics and unpinned memories (run on demand and hourly by the background task).

use super::super::store::Store;
use crate::sqlite::Val;
use serde_json::{json, Value};

const K_MEM: &str = "platform.memory_enabled";
const K_RET: &str = "platform.retention_days";

pub fn memory_enabled(st: &Store) -> bool {
    st.kv_get(K_MEM).map(|v| v != "0").unwrap_or(true)
}

pub fn set_memory_enabled(st: &Store, on: bool) {
    st.kv_set(K_MEM, if on { "1" } else { "0" });
}

pub fn retention_days(st: &Store) -> i64 {
    st.kv_get(K_RET).and_then(|v| v.parse().ok()).unwrap_or(0)
}

pub fn set_retention_days(st: &Store, d: i64) {
    st.kv_set(K_RET, &d.max(0).to_string());
}

fn count(st: &Store, sql: &str, p: &[Val]) -> i64 {
    st.q(sql, p).ok().and_then(|r| r.first().cloned()).map(|r| match &r[0] { Val::Int(i) => *i, _ => 0 }).unwrap_or(0)
}

/// "Forget this": delete memories and wiki pages matching `query` (full-text). Returns what was removed.
pub fn forget(st: &Store, query: &str) -> Value {
    let mut removed = vec![];
    for m in st.search_memories(query, 50) {
        if let Some(id) = m["id"].as_i64() {
            if st.delete_memory(id) {
                removed.push(json!({"memory": id, "title": m["title"]}));
            }
        }
    }
    for w in st.wiki_search(query, 20) {
        if let Some(slug) = w["slug"].as_str() {
            if st.wiki_delete(slug) {
                removed.push(json!({"wiki": slug}));
            }
        }
    }
    json!({"query": query, "removed": removed})
}

pub fn delete_all_memory(st: &Store) -> i64 {
    let n = count(st, "SELECT COUNT(*) FROM memories", &[]);
    let _ = st.exec_batch("DELETE FROM memories; DELETE FROM memories_fts;");
    for w in st.wiki_index(10_000) {
        if let Some(slug) = w["slug"].as_str() {
            st.wiki_delete(slug);
        }
    }
    n
}

/// Delete data older than the retention window. Pinned memories are kept. Returns rows removed per table.
pub fn purge(st: &Store, days: i64, now: f64) -> Value {
    if days <= 0 {
        return json!({"purged": false, "reason": "no retention window set"});
    }
    let cut = now - days as f64 * 86_400.0;
    let mut out = serde_json::Map::new();
    for (table, col, extra) in [("messages", "ts", ""), ("mail", "ts", ""), ("trace", "ts", ""), ("diagnostics", "ts", ""),
                                ("memories", "updated", " AND pinned=0")] {
        let n = count(st, &format!("SELECT COUNT(*) FROM {table} WHERE {col} < ?{extra}"), &[Val::Real(cut)]);
        let _ = st.x(&format!("DELETE FROM {table} WHERE {col} < ?{extra}"), &[Val::Real(cut)]);
        out.insert(table.into(), json!(n));
    }
    let _ = st.exec_batch("DELETE FROM messages_fts WHERE CAST(mid AS INTEGER) NOT IN (SELECT id FROM messages); \
                           DELETE FROM memories_fts WHERE CAST(mid AS INTEGER) NOT IN (SELECT id FROM memories);");
    json!({"purged": true, "older_than_days": days, "removed": out})
}

pub fn status(st: &Store) -> Value {
    json!({"memory_enabled": memory_enabled(st), "retention_days": retention_days(st),
           "memories": count(st, "SELECT COUNT(*) FROM memories", &[]), "messages": count(st, "SELECT COUNT(*) FROM messages", &[])})
}

/// Tools blocked while memory is off (checked through the `allowed` hook).
pub fn memory_tool(name: &str) -> bool {
    matches!(name, "memory_save" | "memory_update" | "learn" | "wiki_write" | "memory_search" | "memory_read" | "wiki_read")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_forget_purge() {
        let st = Store::open(&super::super::util::test_home("priv")).unwrap();
        assert!(memory_enabled(&st));
        set_memory_enabled(&st, false);
        assert!(!memory_enabled(&st));
        set_memory_enabled(&st, true);
        let a = st.add_memory("user", "fact", "Home address", "lives at 12 Gandhi Road Chennai", "", false, "");
        st.add_memory("user", "preference", "Tone", "prefers short replies", "", true, "");
        let f = forget(&st, "Gandhi Road");
        assert_eq!(f["removed"][0]["memory"], json!(a));
        assert!(st.memory(a).is_none());
        // retention: age everything by 40 days
        st.add_message("s1", "user", "text", "old message", &[]);
        st.add_memory("user", "fact", "Old", "old fact", "", false, "");
        let _ = st.x("UPDATE messages SET ts = ts - 40*86400", &[]);
        let _ = st.x("UPDATE memories SET updated = updated - 40*86400", &[]);
        set_retention_days(&st, 30);
        let p = purge(&st, retention_days(&st), super::super::super::store::now());
        assert_eq!(p["removed"]["messages"], json!(1));
        assert_eq!(p["removed"]["memories"], json!(1), "pinned memory survives");
        assert_eq!(status(&st)["memories"], json!(1));
        assert_eq!(delete_all_memory(&st), 1);
        assert_eq!(status(&st)["memories"], json!(0));
        assert!(memory_tool("memory_save") && !memory_tool("web_search"));
    }
}
