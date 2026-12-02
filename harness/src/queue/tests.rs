//! index.rs and queue.rs against tools/gen_fixtures_store.py, including the database files Python wrote.
use super::*;
use crate::index::{chunk_text, fts_query, Index};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_store.json")).unwrap()
}

fn store() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("store")
}

fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("arc-store-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const QUERIES: [(&str, &str); 11] = [("syllabus", "photosynthesis sunlight"), ("syllabus", "ஒளிச்சேர்க்கை"), ("syllabus", "chlorophyl"),
    ("syllabus", "plant food eppadi pannum"), ("syllabus", "a"), ("owner", "notes plants"), ("owner", "powerhouse"),
    ("owner", "sunlight"), ("syllabus", "stomata"), ("syllabus", "பச்சையம்"), ("owner", "zzqq")];

/// Results equal to Python's, bm25 to 1e-9 (Python's SQLite 3.49 and Windows' 3.53 give the same scores).
async fn check_search(ix: &Index, want: &Value, tag: &str) {
    for (i, (s, q)) in QUERIES.iter().enumerate() {
        let got = ix.search(s, q, 5, true).await;
        let w = want[i][2].as_array().unwrap();
        assert_eq!(got.len(), w.len(), "{tag} {q}: count");
        for (g, w) in got.iter().zip(w) {
            for (k, v) in w.as_object().unwrap() {
                if k == "bm25" {
                    assert!((g[k].as_f64().unwrap() - v.as_f64().unwrap()).abs() < 1e-9, "{tag} {q}: bm25 {} vs {v}", g[k]);
                } else {
                    assert_eq!(&g[k], v, "{tag} {q}: {k}");
                }
            }
        }
    }
}

type DocRow = (&'static str, &'static str, Vec<String>, Option<Vec<String>>, &'static str);

fn docs() -> Vec<DocRow> {
    vec![
        ("syllabus", "science10.pdf", vec!["Photosynthesis is how green plants make food using sunlight. ".repeat(30),
            "Chlorophyll absorbs light. The leaf has stomata for gas exchange. ".repeat(20), "Respiration releases energy from glucose.".into()],
         Some(vec!["iv".into(), "v".into(), "vi".into()]), "a1b2c3d4e5f60718"),
        ("syllabus", "tamil10.pdf", vec!["ஒளிச்சேர்க்கை என்பது தாவரங்கள் சூரிய ஒளியைப் பயன்படுத்தி உணவு தயாரிக்கும் முறை. ".repeat(10),
            "இலைகளில் பச்சையம் உள்ளது.".into()], None, "b1b2c3d4e5f60718"),
        ("owner", "notes.md", vec!["My notes: plants need water and sunlight to make food.".into()], None, "c1b2c3d4e5f60718"),
        ("owner", "notes.md", vec!["Second file with the same name: mitochondria is the powerhouse.".into()], None, "d1b2c3d4e5f60718"),
    ]
}

#[tokio::test]
async fn index_matches_python_and_reads_its_database() {
    let g = golden();
    assert_eq!(json!(chunk_text(&format!("  a  b\n\nc {}", "x".repeat(2000)), 900, 150)), g["chunks"]);
    for (q, want) in g["fts_query"].as_object().unwrap() {
        assert_eq!(fts_query(q), want.as_str().unwrap(), "{q:?}");
    }
    let d = tmp("ix");
    let ix = Index::open(&d.join("index.sqlite").display().to_string(), "", "").unwrap();
    let added: Vec<usize> = docs().iter().map(|(s, n, p, l, h)| ix.add_document(s, n, p, true, l.as_deref(), h).unwrap()).collect();
    assert_eq!(json!(added), g["added"]);
    for s in ["syllabus", "owner", "nobody"] {
        assert_eq!(json!(ix.list_documents(s)), g["list"][s], "{s}");
    }
    assert_eq!(json!([ix.has_document("owner", "notes.md", "c1b2c3d4e5f60718"), ix.has_document("owner", "notes.md", "zz")]), g["has"]);
    check_search(&ix, &g["search1"], "rust db").await;
    // the same rows as Python wrote (the MD5 of each chunk included)
    let py = crate::sqlite::Db::open(&d.join("index.sqlite").display().to_string()).unwrap();
    let rows: Vec<Value> = py.query("SELECT scope, doc, page, chunk, hash, src, label FROM docs ORDER BY id", &[]).unwrap()
        .iter().map(|r| Value::Array(r.iter().map(|v| v.to_json()).collect())).collect();
    assert_eq!(json!(rows), g["rows1"]);
    // the database file Python wrote, read by Rust
    let pyfile = d.join("from_python.sqlite");
    std::fs::copy(store().join("index_py.sqlite"), &pyfile).unwrap();
    let pix = Index::open(&pyfile.display().to_string(), "", "").unwrap();
    check_search(&pix, &g["search1"], "python db").await;
    ix.remove_document("owner", "notes.md", Some("c1b2c3d4e5f60718")).unwrap();
    ix.add_document("syllabus", "science10.pdf", &["Replaced page about photosynthesis.".into()], true, None, "a1b2c3d4e5f60718").unwrap();
    check_search(&ix, &g["search2"], "after remove").await;
    for s in ["syllabus", "owner"] {
        assert_eq!(json!(ix.list_documents(s)), g["list2"][s], "{s}");
    }
}

#[tokio::test]
async fn queue_matches_python() {
    let g = golden();
    let d = tmp("q");
    let q = Queue::open(&d.join("queue.sqlite").display().to_string()).unwrap();
    let errs: Vec<String> = [(json!("soon"), Value::Null), (json!(-5), Value::Null), (json!(true), Value::Null)].iter()
        .map(|(ra, ev)| q.add("x", &json!({}), ra, ev, "local").unwrap_err()).collect();
    assert_eq!(json!(errs), json!(g["queue_errors"].as_array().unwrap()[..3]));
    let j1 = q.add("agent_task", &json!({"task": "summarise ch1", "user": "owner"}), &Value::Null, &Value::Null, "owner").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    let j2 = q.add("ingest", &json!({"path": "a.pdf"}), &json!(100.0), &json!(3600.0), "owner").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    let j3 = q.add("agent_task", &json!({"task": "other user's"}), &Value::Null, &Value::Null, "ravi").unwrap();
    q.db().execute("UPDATE jobs SET due=100.0, run_at=100.0 WHERE id=?", &[j2.clone().into()]).unwrap();
    let calls = Arc::new(Mutex::new(vec![]));
    let c2 = calls.clone();
    q.register("agent_task", Arc::new(move |p: Value| {
        let c = c2.clone();
        Box::pin(async move {
            c.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(p.clone());
            let done = p.get("task").or(p.get("path")).cloned().unwrap_or(Value::Null);
            Ok(json!({"done": done, "தமிழ்": true}))
        }) as HandlerFuture
    }));
    q.register("ingest", Arc::new(|_p: Value| Box::pin(async { Err("RuntimeError: boom".to_string()) }) as HandlerFuture));
    let sem = tokio::sync::Semaphore::new(2);
    for jid in [&j1, &j2] {
        q.db().execute("UPDATE jobs SET status='running', attempts=attempts+1 WHERE id=?", &[jid.clone().into()]).unwrap();
        q.run_one(jid, &sem).await;
    }
    assert_eq!(json!(*calls.lock().unwrap_or_else(std::sync::PoisonError::into_inner)), g["handler_calls"]);
    assert_eq!(json!([q.cancel(&j3, Some("owner")), q.cancel(&j3, Some("ravi")), q.cancel("nope", None)]), g["cancel"]);
    let py_ids: Vec<String> = serde_json::from_value(g["queue_ids"].clone()).unwrap();
    let ids = [j1.clone(), j2.clone(), j3.clone()];
    let map_id = |v: &Value| -> Value {
        match v.as_str().and_then(|s| ids.iter().position(|x| x == s)) {
            Some(i) => json!(py_ids[i]),
            None => v.clone(),
        }
    };
    let rows: Vec<Value> = q.db().query("SELECT id, kind, payload, status, every_s, attempts, result, owner, series, due FROM jobs ORDER BY created", &[])
        .unwrap().iter().map(|r| Value::Array(r.iter().map(|v| map_id(&v.to_json())).collect())).collect();
    // due = "now" for a job without run_at: compare that it is a current time, not the exact second
    let now_due = |rows: &[Value]| -> Vec<Value> { rows.iter().map(|r| {
        let mut r = r.clone();
        if r[9].as_f64().is_some_and(|d| d > 1e9) { r[9] = json!("now"); }
        r
    }).collect() };
    assert_eq!(now_due(&rows), now_due(g["queue_rows"].as_array().unwrap()));
    let err = q.get(&j2).unwrap()["error"].as_str().unwrap().to_string();
    assert!(err.starts_with("RuntimeError: boom"), "{err}");
    let get: Map<String, Value> = q.get(&j1).unwrap().into_iter().filter(|(k, _)| k != "run_at" && k != "due").map(|(k, v)| (k.clone(), map_id(&v))).collect();
    let mut want = g["queue_get"].as_object().unwrap().clone();
    want.remove("due");
    assert_eq!(Value::Object(get), Value::Object(want));
    // Python's own queue file
    let pyfile = d.join("from_python.sqlite");
    std::fs::copy(store().join("queue_py.sqlite"), &pyfile).unwrap();
    let pq = Queue::open(&pyfile.display().to_string()).unwrap();
    let listed: Vec<Value> = pq.list(50, Some("owner")).into_iter().map(|j| {
        Value::Object(j.as_object().unwrap().iter().filter(|(k, _)| !["created", "run_at", "error"].contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone())).collect())
    }).collect();
    assert_eq!(json!(listed), g["queue_list_owner"]);
    // Q1: a payload that is not JSON fails the job instead of leaving it running
    pq.db().execute("UPDATE jobs SET payload='{broken', status='running' WHERE id=?", &[json!(py_ids[0]).as_str().unwrap().into()]).unwrap();
    pq.register("agent_task", Arc::new(|_p: Value| Box::pin(async { Ok(json!({})) }) as HandlerFuture));
    pq.run_one(py_ids[0].as_str(), &sem).await;
    assert_eq!(pq.get(&py_ids[0]).unwrap()["status"], "failed");
}

/// P3 2026-11-28: W047-33 a recurring job that fails for good pauses its schedule; CC2-27-22 at most 50 waiting per owner.
#[tokio::test]
async fn failed_schedule_pauses_and_waiting_jobs_are_capped() {
    let d = tmp("qpause");
    let q = Queue::open(&d.join("queue.sqlite").display().to_string()).unwrap();
    q.register("boom", Arc::new(|_p: Value| Box::pin(async move { Err::<Value, String>("always fails".into()) }) as HandlerFuture));
    let j = q.add("boom", &json!({"x": 1}), &Value::Null, &json!(60.0), "o").unwrap();
    let sem = tokio::sync::Semaphore::new(1);
    for _ in 0..3 {
        q.db().execute("UPDATE jobs SET run_at=0 WHERE id=?", &[j.clone().into()]).unwrap();
        q.run_one(&j, &sem).await;
    }
    let rows = q.db().query("SELECT status FROM jobs", &[]).unwrap();
    assert_eq!(rows.len(), 1, "no next occurrence after the run failed for good");
    for i in 0..49 {
        q.add("boom", &json!({"i": i}), &json!(9.9e9), &Value::Null, "p").unwrap();
    }
    q.add("boom", &json!({}), &json!(9.9e9), &Value::Null, "p").unwrap();
    let e = q.add("boom", &json!({}), &json!(9.9e9), &Value::Null, "p").unwrap_err();
    assert!(e.contains("limit is 50"), "{e}");
}

/// P3 2026-11-28 APP-37-09: pause / resume / run now
#[tokio::test]
async fn pause_resume_and_run_now() {
    let d = tmp("qpr");
    let q = Queue::open(&d.join("queue.sqlite").display().to_string()).unwrap();
    let j = q.add("x", &json!({}), &json!(9.9e9), &json!(60.0), "o").unwrap();
    assert!(!q.set_paused(&j, Some("other"), true), "owner-checked");
    assert!(q.set_paused(&j, Some("o"), true));
    assert!(!q.run_now(&j, Some("o")), "a paused job does not run now");
    assert!(q.set_paused(&j, Some("o"), false));
    assert!(q.run_now(&j, Some("o")));
    let ra = q.db().query("SELECT run_at FROM jobs WHERE id=?", &[j.clone().into()]).unwrap();
    assert!(ra[0][0].as_f64().unwrap() < 9.0e9);
}
