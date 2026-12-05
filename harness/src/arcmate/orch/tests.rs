//! Unit tests per item (O1-O6) and a 3-worker integration test against a fake provider with a crash.

use super::db::Orch;
use super::mailbox::{self, NewMsg};
use super::spawn::{self, Isolation, Launch, Limits, Spec};
use super::supervise::{self, SupCfg};
use super::*;
use std::path::{Path, PathBuf};

fn home() -> PathBuf {
    let d = std::env::temp_dir().join(format!("orch-test-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

const BRIEF: &str = "Objective: process the items a-d. Deliverable: out/results.jsonl, one row per item. Deadline: +30m. Budget: $0.10";

fn spec(name: &str, launch: Launch) -> Spec {
    Spec { name: name.into(), brief: BRIEF.into(), launch, ..Default::default() }
}

fn sh(script: &str) -> Launch {
    Launch::Process { cmd: vec!["sh".into(), "-c".into(), script.into()] }
}

fn wait_exit(o: &Orch, name: &str) {
    for _ in 0..100 {
        let w = o.worker(name).unwrap();
        if matches!(spawn::poll(o, None, &w), spawn::Liveness::Exited(_)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("{name} did not exit");
}

fn dead_pid() -> i64 {
    let mut c = std::process::Command::new("true").spawn().unwrap();
    let pid = c.id() as i64;
    c.wait().unwrap();
    pid
}

#[test]
fn o1_spawn_workdir_port_limits_creds() {
    let h = home();
    let o = Orch::open(&h).unwrap();
    let mut sp = spec("w1", sh("ulimit -n > nofile.txt; echo $ORCH_PORT > port.txt; echo \"$ORCH_CRED_HANDLES\" > creds.txt"));
    sp.limits = Limits { nofile: 256, ..Default::default() };
    sp.creds = vec!["custom-cred:abc@api.example.com".into()];
    let w = spawn::spawn(&o, None, &sp).unwrap();
    assert_eq!(Path::new(&w.workdir), h.join("workers/w1").canonicalize().unwrap());
    assert!(w.port >= 48100 && w.pid > 0);
    wait_exit(&o, "w1");
    let rd = |f: &str| std::fs::read_to_string(Path::new(&w.workdir).join(f)).unwrap().trim().to_string();
    assert_eq!(rd("port.txt"), w.port.to_string());
    assert_eq!(rd("nofile.txt"), "256", "rlimit applied");
    assert_eq!(rd("creds.txt"), "custom-cred:abc@api.example.com");
    assert!(rd(".orch/limits.sh").contains("ulimit -n 256"));
    assert!(rd(".orch/brief.md").starts_with("[worker w1 · attempt 1]"));
    // raw secrets are refused, a second worker gets another port
    let mut bad = spec("w2", Launch::Prepare);
    bad.creds = vec!["sk-live-0123456789abcdef0123456789".into()];
    assert!(spawn::spawn(&o, None, &bad).unwrap_err().contains("by handle only"));
    let w2 = spawn::spawn(&o, None, &spec("w2", Launch::Prepare)).unwrap();
    assert_ne!(w2.port, w.port);
    assert!(spawn::spawn(&o, None, &spec("../x", Launch::Prepare)).is_err());
    // container stub writes a spec and runs locally
    let mut c = spec("w3", Launch::Prepare);
    c.isolation = Isolation::ContainerStub;
    let w3 = spawn::spawn(&o, None, &c).unwrap();
    assert!(w3.orch_dir().join("container.json").exists());
}

#[test]
fn o1_ports_registry_and_worktree() {
    let h = home();
    let o = Orch::open(&h).unwrap();
    let p = ports::Ports::new(&o.dir).with_range(48500, 48520);
    let a = p.allocate("a", 0).unwrap();
    assert_eq!(p.allocate("a", 0).unwrap(), a, "same owner, same port");
    let b = p.allocate("b", dead_pid()).unwrap();
    assert_ne!(a, b);
    let rec = p.reclaim_dead().unwrap();
    assert_eq!(rec, vec![(b, "b".to_string())]);
    // a registry shared by two threads never double-allocates
    let hs: Vec<_> = (0..4).map(|i| { let d = o.dir.clone(); std::thread::spawn(move || ports::Ports::new(&d).with_range(48500, 48520).allocate(&format!("t{i}"), 0).unwrap()) }).collect();
    let mut got: Vec<u16> = hs.into_iter().map(|x| x.join().unwrap()).collect();
    got.sort();
    got.dedup();
    assert_eq!(got.len(), 4);
    // worktree isolation, holdout file removed from the checkout
    let repo = h.join("repo");
    std::fs::create_dir_all(repo.join("data")).unwrap();
    std::fs::write(repo.join("a.txt"), "x").unwrap();
    std::fs::write(repo.join("data/holdout.jsonl"), "{\"id\":\"HX-1\"}").unwrap();
    let g = |args: &[&str]| assert!(std::process::Command::new("git").args(args).current_dir(&repo).output().unwrap().status.success());
    g(&["init", "-q"]);
    g(&["add", "."]);
    g(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "init"]);
    evidence::add_holdout(&o, "HX-1", &repo.join("data/holdout.jsonl").display().to_string(), "").unwrap();
    let mut sp = spec("wt", Launch::Prepare);
    sp.isolation = Isolation::Worktree;
    sp.repo = repo.display().to_string();
    let w = spawn::spawn(&o, None, &sp).unwrap();
    assert!(Path::new(&w.workdir).join("a.txt").exists());
    assert!(!Path::new(&w.workdir).join("data/holdout.jsonl").exists(), "holdout removed from worktree");
}

#[test]
fn o2_brief_lint() {
    let t = now();
    let e = brief::lint("Do the thing for me please, quickly and well.", "", None, t, 330).unwrap_err();
    assert!(e.contains("Deadline") && e.contains("Budget") && e.contains("Deliverable"), "{e}");
    let l = brief::lint(BRIEF, "", None, t, 330).unwrap();
    assert!((l.deadline.unwrap() - (t + 1800.0)).abs() < 2.0);
    assert_eq!(l.budget_usd, Some(0.10));
    let l = brief::lint("Objective: summarise. Deliverable: write report.md. Deadline: 2099-01-01T10:00. Budget: 200k tokens", "", None, t, 0).unwrap();
    assert_eq!(l.budget_tokens, Some(200_000));
    assert!(brief::lint("Objective: x. Deliverable: write a.md. Deadline: 2001-01-01T10:00. Budget: $1", "", None, t, 0).unwrap_err().contains("past"));
    // explicit args count
    assert!(brief::lint("Objective: compare prices and write the table to out.md for the team, nothing else needed here.", "+20m", Some(0.2), t, 0).is_ok());
    assert!(spawn::spawn(&Orch::open(&home()).unwrap(), None, &Spec { name: "x".into(), brief: "go".into(), ..Default::default() }).is_err());
}

#[test]
fn o3_mailbox_dedup_priority_attachments_crash() {
    let h = home();
    let o = Orch::open(&h).unwrap();
    let w = spawn::spawn(&o, None, &spec("m1", Launch::Process { cmd: vec!["true".into()] })).unwrap();
    let send = |id: &str, p: &str, atts: Vec<String>| mailbox::send(&o, NewMsg { msg_id: Some(id.into()), from: "orch".into(), to: "m1".into(),
        priority: p.into(), kind: "message".into(), text: format!("text {id}"), attachments: atts }).unwrap();
    std::fs::create_dir_all(h.join("att/dir")).unwrap();
    std::fs::write(h.join("att/f.txt"), "file").unwrap();
    std::fs::write(h.join("att/dir/g.txt"), "g").unwrap();
    assert!(!send("a", "low", vec![]).1);
    assert!(send("a", "low", vec![]).1, "dedup by msg_id");
    let (_, d) = send("b", "high", vec![h.join("att/f.txt").display().to_string(), h.join("att/dir").display().to_string()]);
    assert!(!d);
    std::fs::remove_dir_all(h.join("att")).unwrap();
    let got = mailbox::take(&o, "m1", 10, 60.0).unwrap();
    assert_eq!(got.iter().map(|m| m.msg_id.as_str()).collect::<Vec<_>>(), vec!["b", "a"], "high first");
    assert_eq!(got[0].attachments.len(), 2);
    assert!(Path::new(&got[0].attachments[0]).exists(), "copied at send time");
    let (files, _) = tar::extract_tgz(Path::new(&got[0].attachments[1]), &h.join("x")).unwrap();
    assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), "g");
    // crash with both in flight: reopen, recover, deliver; the receiver sees each once
    drop(got);
    drop(o);
    let o = Orch::open(&h).unwrap();
    assert!(mailbox::take(&o, "m1", 10, 60.0).unwrap().is_empty(), "still leased");
    assert_eq!(mailbox::recover(&o), 2);
    assert_eq!(supervise::pump(&o, None, 60.0), 2);
    let _ = mailbox::recover(&o);
    assert_eq!(supervise::pump(&o, None, 60.0), 0, "acked rows are not redelivered");
    assert_eq!(std::fs::read_dir(w.orch_dir().join("inbox")).unwrap().count(), 2);
    // a redelivery (crash after write, before ack) overwrites the same inbox file
    o.x("UPDATE orch_mail SET state='pending' WHERE msg_id='a'", &[]).unwrap();
    supervise::pump(&o, None, 60.0);
    assert_eq!(std::fs::read_dir(w.orch_dir().join("inbox")).unwrap().count(), 2);
    // list / follow_up / interrupt / rename
    assert_eq!(mailbox::list(&o, "m1", "delivered", 10).len(), 2);
    supervise::follow_up(&o, None, "m1", "also do e", "", Some("f1".into()), vec![]).unwrap();
    assert!(supervise::follow_up(&o, None, "m1", "also do e", "", Some("f1".into()), vec![]).unwrap().1);
    assert!(supervise::interrupt(&o, None, "m1", "").unwrap().contains("interrupted"));
    supervise::rename(&o, None, "m1", "Item cruncher").unwrap();
    assert_eq!(o.worker("m1").unwrap().display, "Item cruncher");
    // outbox ingest: a worker's file becomes one row even if ingested twice
    std::fs::write(w.orch_dir().join("outbox/r1.json"), r#"{"kind":"message","to":"user","text":"hi"}"#).unwrap();
    assert_eq!(mailbox::ingest_outbox(&o, &w).len(), 1);
    std::fs::write(w.orch_dir().join("outbox/r1.json"), r#"{"kind":"message","to":"user","text":"hi"}"#).unwrap();
    assert_eq!(mailbox::ingest_outbox(&o, &w).len(), 0);
    supervise::pump(&o, None, 60.0);
    assert_eq!(std::fs::read_to_string(o.dir.join("user_inbox.jsonl")).unwrap().lines().count(), 1);
}

#[test]
fn o4_supervision_pings_escalates_stalls_reclaims() {
    let h = home();
    let o = Orch::open(&h).unwrap();
    let mut sp = spec("s1", Launch::Prepare);
    sp.checkpoints = vec![("plan".into(), format!("{}", now() as i64 + 1)), ("draft".into(), "+30m".into())];
    sp.stall_s = 1.0;
    spawn::spawn(&o, None, &sp).unwrap();
    o.set_status("s1", "running");
    let cfg = SupCfg { ping_grace_s: 0.0, ..Default::default() };
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let a1 = supervise::tick(&o, None, &cfg);
    assert!(a1.iter().any(|a| a["action"] == "ping" && a["checkpoint"] == "plan"), "{a1:?}");
    assert!(a1.iter().any(|a| a["action"] == "stall_ping"));
    let a2 = supervise::tick(&o, None, &cfg);
    assert!(a2.iter().any(|a| a["action"] == "escalate"), "{a2:?}");
    assert_eq!(o.worker("s1").unwrap().escalated, 1);
    let ui = std::fs::read_to_string(o.dir.join("user_inbox.jsonl")).unwrap();
    assert!(ui.contains("needs attention"));
    assert_eq!(supervise::tick(&o, None, &cfg).iter().filter(|a| a["action"] == "escalate").count(), 0, "escalate once");
    // meeting the checkpoint stops the pings for it
    let w = o.worker("s1").unwrap();
    let m = mailbox::get(&o, &mailbox::send(&o, NewMsg { from: "s1".into(), to: "orch".into(), kind: "checkpoint".into(), text: "plan".into(), ..Default::default() }).unwrap().0).unwrap();
    supervise::on_message(&o, &w, &m, &serde_json::json!({}));
    assert!(!supervise::tick(&o, None, &cfg).iter().any(|a| a["checkpoint"] == "plan"));
    // lock leak: past TTL, dead pid -> reclaimed and broadcast to live workers
    assert!(ports::lock_acquire(&o.dir, "build", "ghost", dead_pid(), -1.0).unwrap());
    assert!(!ports::lock_acquire(&o.dir, "build", "other", std::process::id() as i64, 60.0).unwrap(), "held");
    let a = supervise::tick(&o, None, &cfg);
    assert!(a.iter().any(|x| x["action"] == "reclaim"), "{a:?}");
    assert!(mailbox::list(&o, "s1", "", 50).iter().any(|m| m.kind == "lock_reclaimed"));
    assert!(ports::lock_acquire(&o.dir, "build", "other", std::process::id() as i64, 60.0).unwrap());
    // a live holder past TTL is not reclaimed
    assert!(ports::lock_acquire(&o.dir, "live", "me", std::process::id() as i64, -1.0).unwrap());
    assert!(ports::reclaim_locks(&o.dir).is_empty());
}

#[test]
fn o5_ledger_dedup_cap_reconcile() {
    let o = Orch::open(&home()).unwrap();
    let e = |id: &str, w: &str, c: f64| ledger::Entry { request_id: id.into(), worker: w.into(), cost: c, prompt: 10, ..Default::default() };
    assert!(ledger::record(&o, &e("r1", "a", 0.02)).unwrap());
    assert!(!ledger::record(&o, &e("r1", "a", 0.02)).unwrap(), "same request id is not counted twice");
    assert!(ledger::record(&o, &e("r2", "b", 0.03)).unwrap());
    assert!((ledger::total(&o) - 0.05).abs() < 1e-9);
    assert!(ledger::record(&o, &e("", "b", 0.03)).is_err());
    assert!(ledger::admit(&o, "a", 1.0).is_ok(), "no cap");
    assert_eq!(ledger::set_cap(&o, 0.06).unwrap(), 0.0);
    assert!(ledger::admit(&o, "a", 0.005).is_ok());
    assert!(ledger::admit(&o, "a", 0.02).unwrap_err().contains("global cap"));
    // the cap change is visible to every thread at once and persisted
    let hs: Vec<_> = (0..4).map(|_| { let c = f64::from_bits(o.cap.load(std::sync::atomic::Ordering::SeqCst)); std::thread::spawn(move || c) }).collect();
    assert!(hs.into_iter().all(|x| x.join().unwrap() == 0.06));
    assert_eq!(o.kv("global_cap_usd"), "0.06");
    assert!(ledger::set_cap(&o, -1.0).is_err());
    // per-worker budget
    let mut sp = spec("bw", Launch::Prepare);
    sp.budget_usd = Some(0.01);
    spawn::spawn(&o, None, &sp).unwrap();
    ledger::set_cap(&o, 0.0).unwrap();
    assert!(ledger::record(&o, &e("r3", "bw", 0.01)).unwrap());
    assert!(ledger::admit(&o, "bw", 0.001).unwrap_err().contains("bw's budget"));
    // reconcile: stub, then a balance command (opening captured, then drift computed)
    assert_eq!(ledger::reconcile(&o, &ledger::NoBalanceApi, 0.01)["ok"], true);
    o.set_kv("opening_balance", "10.0");
    let r = ledger::reconcile(&o, &ledger::CommandBalance(vec!["sh".into(), "-c".into(), "echo '{\"balance\": 9.94}'".into()]), 0.001);
    assert_eq!(r["ok"], true, "{r}");
    let r = ledger::reconcile(&o, &ledger::CommandBalance(vec!["sh".into(), "-c".into(), "echo 9.5".into()]), 0.001);
    assert_eq!(r["ok"], false);
    assert!((r["drift_usd"].as_f64().unwrap() - 0.44).abs() < 1e-6);
    assert!(ledger::summary(&o)["workers"].as_array().unwrap().len() == 3);
}

#[test]
fn o6_evidence_recount_bundles_holdout() {
    let h = home();
    let o = Orch::open(&h).unwrap();
    assert_eq!(evidence::claimed("Done: 12 results written, 3 files"), Some(12));
    assert_eq!(evidence::claimed("I found 7 relevant sources"), Some(7));
    let d = h.join("a");
    std::fs::create_dir_all(&d).unwrap();
    let wr = |n: &str, t: &str| { std::fs::write(d.join(n), t).unwrap(); d.join(n) };
    assert_eq!(evidence::count(&wr("x.jsonl", "{}\n{}\n\n{}\n")).unwrap(), 3);
    assert_eq!(evidence::count(&wr("x.json", "{\"rows\": [1,2]}")).unwrap(), 2);
    assert_eq!(evidence::count(&wr("x.csv", "a,b\n1,2\n3,4\n")).unwrap(), 2);
    assert_eq!(evidence::count(&wr("x.md", "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n")).unwrap(), 2);
    assert_eq!(evidence::count(&wr("y.md", "# t\n- one\n- two\n1. three\n")).unwrap(), 3);
    // worker claim vs artifacts
    let w = spawn::spawn(&o, None, &spec("e1", Launch::Prepare)).unwrap();
    std::fs::create_dir_all(Path::new(&w.workdir).join("out")).unwrap();
    std::fs::write(Path::new(&w.workdir).join("out/r.jsonl"), "{}\n{}\n").unwrap();
    mailbox::send(&o, NewMsg { from: "e1".into(), to: "orch".into(), kind: "final".into(), text: "3 results".into(), ..Default::default() }).unwrap();
    let c = evidence::check_worker(&o, &w, None, &[]);
    assert_eq!((c["claimed"].as_i64(), c["counted"].as_i64(), c["match"].as_bool()), (Some(3), Some(2), Some(false)));
    assert_eq!(evidence::check_worker(&o, &w, Some(2), &["out/r.jsonl".into()])["match"], true);
    // bundles: one good, one with a path-traversal entry
    let good = h.join("good.tgz");
    tar::write_tgz(&Path::new(&w.workdir).join("out"), &good).unwrap();
    let evil = h.join("evil.tgz");
    {
        use std::io::Write;
        let mut gz = flate2::write::GzEncoder::new(std::fs::File::create(&evil).unwrap(), flate2::Compression::default());
        let data = b"{}\n";
        gz.write_all(&tar::header("../escape.jsonl", data.len() as u64, false).unwrap()).unwrap();
        gz.write_all(data).unwrap();
        gz.write_all(&vec![0u8; 512 - data.len() + 1024]).unwrap();
        gz.finish().unwrap();
    }
    let agg = evidence::aggregate(&o, &[("e1".into(), good, Some(2)), ("e2".into(), evil, Some(1))]);
    assert_eq!(agg["counted_total"], 2);
    assert_eq!(agg["mismatches"], serde_json::json!(["e2"]), "{agg}");
    assert!(!h.join("orch/evidence/escape.jsonl").exists() && !h.join("orch/escape.jsonl").exists());
    // holdout: refused as attachment / read / spawn attachment; contamination grep
    let ho = wr("holdout.jsonl", "{\"id\":\"HOLD-777\"}\n");
    evidence::add_holdout(&o, "HOLD-777", &ho.display().to_string(), "eval set").unwrap();
    assert!(evidence::guarded_read(&o, &ho, 100).unwrap_err().contains("holdout"));
    assert!(mailbox::send(&o, NewMsg { from: "orch".into(), to: "e1".into(), attachments: vec![ho.display().to_string()], ..Default::default() }).is_err());
    let mut sp = spec("e3", Launch::Prepare);
    sp.attachments = vec![ho.display().to_string()];
    assert!(spawn::spawn(&o, None, &sp).is_err());
    assert_eq!(evidence::contamination(&o, &o.workers())["clean"], true);
    std::fs::write(Path::new(&w.workdir).join("out/leak.txt"), "answer for HOLD-777 is 4").unwrap();
    let c = evidence::contamination(&o, &o.workers());
    assert_eq!(c["clean"], false);
    assert_eq!(c["hits"][0]["worker"], "e1");
}

/// Three process workers against a fake provider script; worker 2 crashes (SIGKILL) mid-run holding a lock.
/// Expect: crash detected, lock reclaimed, rerun with skip-done finishes without redoing items, the ledger counts
/// every request once (a replayed usage file is ignored), and worker 3's inflated claim is flagged.
#[test]
fn integration_three_workers_with_crash() {
    let h = home();
    let o = Orch::open(&h).unwrap();
    let fake = h.join("fake_provider.sh");
    std::fs::write(&fake, r#"#!/bin/sh
# fake provider worker: "calls the model" once per item, writes a result row, a usage record and the done-list
mode="$1"; locks="$2"
mkdir -p out
echo "{\"kind\":\"checkpoint\",\"label\":\"start\"}" > .orch/outbox/cp-start-$ORCH_ATTEMPT.json
for it in a b c d; do
  grep -qx "$it" .orch/done.txt && continue
  echo "{\"item\":\"$it\",\"by\":\"$ORCH_NAME\",\"attempt\":$ORCH_ATTEMPT}" >> out/results.jsonl
  echo "$it" >> .orch/done.txt
  echo "{\"kind\":\"usage\",\"request_id\":\"fp-$ORCH_NAME-$it\",\"model\":\"fake\",\"prompt\":100,\"completion\":20,\"cost\":0.01}" > .orch/outbox/u-$it.tmp
  mv .orch/outbox/u-$it.tmp .orch/outbox/u-$it.json
  if [ "$mode" = crash ] && [ "$ORCH_ATTEMPT" = 1 ] && [ "$it" = b ]; then
    echo "{\"owner\":\"$ORCH_NAME\",\"pid\":$$,\"expires\":0}" > "$locks/shared-index.lock"
    sleep 0.3
    kill -9 $$
  fi
  sleep 0.05
done
# a replayed usage record (same request id) must not be counted twice
echo "{\"kind\":\"usage\",\"request_id\":\"fp-$ORCH_NAME-a\",\"cost\":0.01}" > .orch/outbox/replay.json
n=4; [ "$mode" = inflate ] && n=5
echo "{\"kind\":\"final\",\"text\":\"finished: $n results in out/results.jsonl\"}" > .orch/outbox/zz-final.json
sleep 0.3
"#).unwrap();
    let locks = o.dir.join("locks").display().to_string();
    for (n, mode) in [("w1", "ok"), ("w2", "crash"), ("w3", "inflate")] {
        let mut sp = spec(n, Launch::Process { cmd: vec!["sh".into(), fake.display().to_string(), mode.into(), locks.clone()] });
        sp.checkpoints = vec![("start".into(), "+10m".into())];
        spawn::spawn(&o, None, &sp).unwrap();
    }
    let cfg = SupCfg { ping_grace_s: 0.0, ..Default::default() };
    let mut all = vec![];
    for _ in 0..200 {
        all.extend(supervise::tick(&o, None, &cfg));
        if o.workers().iter().all(|w| w.status == "done") && o.children.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let st: Vec<(String, String, i64)> = o.workers().iter().map(|w| (w.name.clone(), w.status.clone(), w.attempt)).collect();
    assert!(st.iter().all(|(_, s, _)| s == "done"), "{st:?}\n{all:?}");
    assert_eq!(o.worker("w2").unwrap().attempt, 2, "crashed worker rerun once");
    assert!(all.iter().any(|a| a["worker"] == "w2" && a["action"] == "dead"));
    // the lock w2 held is reclaimed either by its death handling or by the leak sweep (whichever runs first)
    let ev = o.events(None, 200);
    assert!(ev.iter().any(|e| (e["kind"] == "dead" || e["kind"] == "lock_leak") && e["detail"].as_str().unwrap().contains("shared-index")), "{ev:?}");
    assert!(!o.dir.join("locks/shared-index.lock").exists());
    // skip-done: w2's results hold each item exactly once across both attempts
    let rows = std::fs::read_to_string(h.join("workers/w2/out/results.jsonl")).unwrap();
    let items: Vec<&str> = rows.lines().collect();
    assert_eq!(items.len(), 4, "{rows}");
    assert!(items[0].contains("\"attempt\":1") && items[3].contains("\"attempt\":2"));
    assert!(std::fs::read_to_string(h.join("workers/w2/.orch/brief.md")).unwrap().contains("skip these): a, b"));
    // ledger: 12 requests once each (3 replays ignored)
    let l = ledger::summary(&o);
    assert!((l["spent_usd"].as_f64().unwrap() - 0.12).abs() < 1e-9, "{l}");
    assert!(l["workers"].as_array().unwrap().iter().all(|w| w["requests"] == 4));
    // checkpoints met, none missed
    assert!(o.workers().iter().all(|w| w.misses == 0));
    // evidence: w3 claimed 5, has 4
    let ev: Vec<serde_json::Value> = o.workers().iter().map(|w| evidence::check_worker(&o, w, None, &["out/results.jsonl".into()])).collect();
    let bad: Vec<&str> = ev.iter().filter(|e| e["match"] == false).filter_map(|e| e["worker"].as_str()).collect();
    assert_eq!(bad, vec!["w3"], "{ev:?}");
    // ports released when done
    assert_eq!(ports::Ports::new(&o.dir).list(), serde_json::json!({}));
}
