//! P4: file checkpoints (checkpointing.md, CC-20261125).
use super::*;

fn tdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("arc-p4-{tag}-{}-{}", std::process::id(), uuid::Uuid::new_v4().simple()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    d
}

fn rd(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

#[test]
fn p4_snapshot_restore_absent_and_bash_after_edit() {
    let d = tdir("restore");
    let (root, st) = (d.join("work"), Store::open(&d.join("ck"), "s1"));
    let (a, new, bash_only) = (root.join("a.txt"), root.join("sub").join("new.txt"), root.join("c.txt"));
    std::fs::write(&a, "v1").unwrap();
    // turn 1: edit a.txt, create sub/new.txt (absent before), then "bash" changes a.txt again
    assert_eq!(st.begin_turn("first prompt"), 1);
    st.track(&a);
    std::fs::write(&a, "v2").unwrap();
    st.track(&a); // a second write in the same turn keeps the first snapshot
    st.track(&new);
    std::fs::create_dir_all(new.parent().unwrap()).unwrap();
    std::fs::write(&new, "n").unwrap();
    std::fs::write(&a, "v2-bash").unwrap();
    st.end_turn();
    let cps = st.checkpoints();
    assert_eq!(cps[0].files.get(&a.display().to_string()), Some(&Some(sha1_hex(b"v1"))));
    assert_eq!(cps[0].files.get(&new.display().to_string()), Some(&None), "absent before turn 1");
    assert_eq!(cps[0].changed.len(), 2, "{:?}", cps[0].changed);
    // turn 2: only bash touches the tracked a.txt and an untracked c.txt (checkpointing.md:74-76)
    assert_eq!(st.begin_turn("second prompt"), 2);
    std::fs::write(&a, "v3").unwrap();
    std::fs::write(&bash_only, "bash only").unwrap();
    st.end_turn();
    assert_eq!(st.checkpoints()[1].changed, vec![a.display().to_string()], "checkpointing.md:78: bash change to a tracked file counts");
    let rows = st.list();
    assert_eq!((rows[0]["prompt"].as_str(), rows[0]["has_code_changes"].as_bool()), (Some("first prompt"), Some(true)));
    assert_eq!(rows[1]["has_code_changes"], true);
    // restore to 2: a.txt as bash left it after turn 1; new.txt kept; c.txt untouched
    let r = st.restore(2, &root);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!((rd(&a).as_deref(), rd(&new).as_deref()), (Some("v2-bash"), Some("n")));
    assert_eq!(rd(&bash_only).as_deref(), Some("bash only"));
    // restore to 1: a.txt original, new.txt deleted (it did not exist), c.txt still untracked
    let r = st.restore(1, &root);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(rd(&a).as_deref(), Some("v1"));
    assert!(!new.exists() && r["deleted"][0] == json!(new.display().to_string()), "{r}");
    assert_eq!(rd(&bash_only).as_deref(), Some("bash only"));
    assert_eq!(st.list()[0]["has_code_changes"], false, "nothing left to restore");
    assert_eq!(st.restore(9, &root)["ok"], false);
    // saved with the session: a fresh process reads the same checkpoints
    let idx: Value = serde_json::from_str(&std::fs::read_to_string(st.dir().join("index.json")).unwrap()).unwrap();
    assert_eq!(idx["checkpoints"].as_array().unwrap().len(), 2);
    assert_eq!(idx["next_turn"], 3);
}

#[test]
fn p4_first_snapshot_path_outside_and_links() {
    let d = tdir("links");
    let (root, st) = (d.join("work"), Store::open(&d.join("ck"), "s2"));
    let b = root.join("b.txt");
    std::fs::write(&b, "orig").unwrap();
    st.begin_turn("one");
    st.begin_turn("two");
    // first tracked in turn 2: restoring to 1 uses its first snapshot (checkpointing.md:20)
    st.track(&b);
    std::fs::write(&b, "x").unwrap();
    assert_eq!(st.restore(1, &root)["restored"][0], json!(b.display().to_string()));
    assert_eq!(rd(&b).as_deref(), Some("orig"));
    // a path outside the chat's folder is never written
    let out = d.join("outside.txt");
    std::fs::write(&out, "o1").unwrap();
    st.track(&out);
    std::fs::write(&out, "o2").unwrap();
    let r = st.restore(2, &root);
    assert_eq!(rd(&out).as_deref(), Some("o2"));
    assert_eq!(r["skipped"][0]["reason"], "outside the chat's folder", "{r}");
    // a hard-linked file is skipped with the documented warning (checkpointing.md:97-99)
    let h = root.join("h.txt");
    std::fs::write(&h, "h1").unwrap();
    st.track(&h);
    std::fs::write(&h, "h2").unwrap();
    std::fs::hard_link(&h, root.join("h-link.txt")).unwrap();
    let r = st.restore(2, &root);
    assert_eq!(rd(&h).as_deref(), Some("h2"));
    assert!(r["skipped"].as_array().unwrap().iter().any(|s| s["reason"] == "hard link"), "{r}");
    assert_eq!(r["warning"], "Restored the code, but skipped 2 files");
}

#[test]
fn p4_cap_100_and_rewind_numbering() {
    let d = tdir("cap");
    let (root, st) = (d.join("work"), Store::open(&d.join("ck"), "s3"));
    let f = root.join("f.txt");
    std::fs::write(&f, "start").unwrap();
    for i in 1..=105 {
        assert_eq!(st.begin_turn(&format!("p{i}")), i);
        st.track(&f);
        std::fs::write(&f, format!("after {i}")).unwrap();
        st.end_turn();
    }
    let cps = st.checkpoints();
    assert_eq!(cps.len(), MAX_CHECKPOINTS);
    assert_eq!((cps[0].turn, cps[99].turn), (6, 105));
    // discarded checkpoints' snapshots are gone, except the file's first one (checkpointing.md:20)
    let blobs = std::fs::read_dir(st.dir().join("blobs")).unwrap().count();
    assert_eq!(blobs, 101, "100 checkpoints + the first snapshot");
    assert!(st.dir().join("blobs").join(sha1_hex(b"start")).is_file());
    assert_eq!(st.restore(3, &root)["ok"], false, "checkpoint 3 was discarded");
    assert_eq!(st.restore(6, &root)["ok"], true);
    assert_eq!(rd(&f).as_deref(), Some("after 5"));
    // a conversation rewind to 50: the next message is 50 again and replaces checkpoints 50..
    st.mark_rewind(50);
    assert_eq!(st.begin_turn("again"), 50);
    let cps = st.checkpoints();
    assert_eq!((cps.len(), cps.last().unwrap().turn, cps.last().unwrap().prompt.as_str()), (45, 50, "again"));
}

#[test]
fn p4_retention_sweep() {
    let d = tdir("sweep");
    let base = d.join("ck");
    let old = Store::open(&base, "old-session");
    old.begin_turn("x");
    let fresh = Store::open(&base, "fresh-session");
    fresh.begin_turn("y");
    let idx = old.dir().join("index.json");
    let f = std::fs::File::options().write(true).open(&idx).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(40 * 86_400)).unwrap();
    drop(f);
    assert_eq!(sweep(&base, RETENTION_DAYS, None), 1);
    assert!(!old.dir().exists() && fresh.dir().join("index.json").is_file());
}

/// W003-17: no file is deleted after a write of the same restore failed; W016-35: a restore that had files to put
/// back and restored none reports ok=false.
#[test]
fn p4_failed_write_keeps_deletions_and_reports_failure() {
    let d = tdir("failwrite");
    let (root, st) = (d.join("work"), Store::open(&d.join("ck"), "s1"));
    let (a, new) = (root.join("a.txt"), root.join("new.txt"));
    std::fs::write(&a, "v1").unwrap();
    st.begin_turn("first");
    st.track(&a);
    st.track(&new);
    std::fs::write(&new, "n").unwrap();
    // a.txt becomes a folder, so writing it back fails
    std::fs::remove_file(&a).unwrap();
    std::fs::create_dir_all(a.join("x")).unwrap();
    st.end_turn();
    let r = st.restore(1, &root);
    assert_eq!(r["ok"], false, "{r}");
    assert!(new.exists(), "new.txt is not deleted after the failed write: {r}");
    assert!(r["deleted"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["skipped"].to_string().contains("not deleted"), "{r}");
    // the folder gone, the same restore works: a.txt written, new.txt deleted
    std::fs::remove_dir_all(&a).unwrap();
    let r = st.restore(1, &root);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(rd(&a).as_deref(), Some("v1"));
    assert!(!new.exists(), "{r}");
    // nothing left to restore is not a failure
    assert_eq!(st.restore(1, &root)["ok"], true);
}
