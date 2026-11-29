//! ingest.rs against tools/gen_fixtures_ingest.py: the same uploads, the same scripted vision replies.
use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_ingest.json")).unwrap()
}

/// The fake vision model of the Python script: a page transcription per "This is page N of", else the image line.
async fn vision_stub(calls: Arc<std::sync::Mutex<Vec<Value>>>) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let calls = calls.clone();
            tokio::spawn(async move {
                let (mut buf, mut tmp) = (vec![], vec![0u8; 1 << 16]);
                loop {
                    let n = s.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    let t = String::from_utf8_lossy(&buf);
                    if let Some(i) = t.find("\r\n\r\n") {
                        let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                        if buf.len() >= i + 4 + len {
                            break;
                        }
                    }
                }
                let t = String::from_utf8_lossy(&buf).into_owned();
                let body: Value = t.find("\r\n\r\n").and_then(|i| serde_json::from_str(&t[i + 4..]).ok()).unwrap_or(json!({}));
                let text = body["messages"][0]["content"].as_array().and_then(|c| c.iter().find(|p| p["type"] == "text"))
                    .and_then(|p| p["text"].as_str()).unwrap_or("").to_string();
                calls.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(json!({"lead": text.split(". ").next().unwrap_or(""), "temperature": body.get("temperature"),
                                                  "max_tokens": body.get("max_tokens")}));
                let content = match Regex::new(r"^This is page (\d+) of").unwrap().captures(&text) {
                    Some(c) => format!("## Page {}\nTranscribed text of page {} with a [Figure: bar chart] in it.", &c[1], &c[1]),
                    None => "A red square on a white page.".into(),
                };
                let out = json!({"choices": [{"message": {"content": content}, "finish_reason": "stop"}], "usage": {}}).to_string();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
                let _ = s.write_all(resp.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    base
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ingest_matches_python() {
    if std::env::var_os("ARCNAVE_ROOT").is_none() && Path::new(r"D:\arcnave\harness").exists() {
        std::env::set_var("ARCNAVE_ROOT", r"D:\arcnave\harness");
    }
    let g = golden();
    let up = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("ingest");
    let base = std::env::temp_dir().join(format!("arc-ingest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let calls = Arc::new(std::sync::Mutex::new(vec![]));
    let mut s = Settings::default();
    s.paths.uploads_dir = base.join("uploads").display().to_string();
    s.llm.base_url = vision_stub(calls.clone()).await;
    s.llm.max_retries = 0;
    let s = Arc::new(s);
    let index = Arc::new(Index::open(&base.join("index.sqlite").display().to_string(), "", "").unwrap());
    let ing = Ingestor::new(s.clone(), LlmClient::new(s.clone()), index.clone());
    for (key, want) in g["cases"].as_object().unwrap() {
        let name = key.split(' ').next().unwrap();
        let force = key.ends_with(" force");
        let r = ing.ingest(&up.join(name), "owner", "t", force).await;
        if let Some(e) = want.get("error") {
            assert_eq!(json!(r.clone().err()), *e, "{key}");
            continue;
        }
        let m = r.unwrap_or_else(|e| panic!("{key}: {e}"));
        let mut mm = m.as_object().unwrap().clone();
        mm.remove("seconds");
        mm.remove("dir");
        assert_eq!(Value::Object(mm), want["manifest"], "{key}: manifest");
        let d = PathBuf::from(m["dir"].as_str().unwrap());
        let n = m["pages"].as_u64().unwrap() as usize;
        let pages: Vec<String> = if m.get("binary").is_some() { vec![] } else {
            (1..=n).map(|i| std::fs::read_to_string(d.join("pages").join(format!("{i:03}.md"))).unwrap()).collect()
        };
        let full = std::fs::read_to_string(d.join("full.md")).ok();
        let orig = std::fs::read_to_string(up.join(name)).unwrap_or_default();
        if orig.contains("\r\n") {
            // IG2: Python wrote the CRLF text in text mode (\r\n -> \r\r\n), so every line break came back doubled
            assert_eq!(want["pages"][0].as_str().unwrap(), orig.replace("\r\n", "\n\n"), "{key}: Python doubles line breaks");
            assert_eq!(pages, vec![orig.clone()], "{key}: Rust keeps the text as uploaded");
            assert_eq!(full, Some(format!("## Page 1\n{orig}")));
        } else {
            assert_eq!(json!(pages), want["pages"], "{key}: pages");
            assert_eq!(json!(full), want["full"], "{key}: full.md");
        }
        assert_eq!(json!(manifest_summary(&m)), want["summary"], "{key}: summary");
        let mut files = vec![];
        let mut stack = vec![d.clone()];
        while let Some(x) = stack.pop() {
            for e in std::fs::read_dir(&x).unwrap().flatten() {
                if e.path().is_dir() { stack.push(e.path()) } else { files.push(e.path().strip_prefix(&d).unwrap().to_string_lossy().replace('\\', "/")) }
            }
        }
        files.sort();
        assert_eq!(json!(files), want["files"], "{key}: files");
    }
    let got = calls.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let want = g["vlm_calls"].as_array().unwrap();
    assert_eq!(got.len(), want.len(), "vision calls");
    let mut gl: Vec<String> = got.iter().map(|c| c["lead"].as_str().unwrap().to_string()).collect();
    let mut wl: Vec<String> = want.iter().map(|c| c["lead"].as_str().unwrap().to_string()).collect();
    gl.sort();
    wl.sort();
    assert_eq!(gl, wl, "vision calls (pages run in parallel, so in any order)");
    for (i, q) in ["Photosynthesis", "Ravi", "Transcribed page", "தமிழ்"].iter().enumerate() {
        let r = index.search("owner", q, 3, true).await;
        let w = g["search"][i].as_array().unwrap();
        assert_eq!(r.len(), w.len(), "search {q}");
        for (a, b) in r.iter().zip(w) {
            for k in ["doc", "page", "text", "src", "label"] {
                assert_eq!(a[k], b[k], "search {q}: {k}");
            }
        }
    }
    for (t, want) in g["labels"].as_object().unwrap() {
        assert_eq!(printed_page_label(t, 4), want.as_str().unwrap(), "{t:?}");
    }
    let defect: Vec<f64> = ["நல்ல\u{fffd} சொல் word", "தமி中文 a b", ""].iter().map(|t| page_defect_ratio(t)).collect();
    assert_eq!(json!(defect), g["defect"]);
    let cfg = &s.ingest;
    let oks: Vec<bool> = [json!({"route": ["text"]}), json!({"route": ["vlm"], "ingest_version": 2}), json!({"warnings": [{"issue": "cut"}]}),
                          json!({"route": ["vlm"], "ingest_version": 3, "warnings": [{"issue": "empty"}]})].iter().map(|m| cache_ok(m, cfg)).collect();
    assert_eq!(json!(oks), g["cache_ok"]);
}

/// Log 2026-11-16: a manifest written before the data folder moved (dir = D:\arcnave-local\...) gave an empty
/// /work/docs/<hash>/; the upload is copied from its folder under uploads_dir now.
#[test]
fn link_uses_current_upload_folder_not_stale_dir() {
    let base = std::env::temp_dir().join(format!("arc-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let h = "e9c941d06491bb9d";
    let up = base.join("uploads").join(h);
    std::fs::create_dir_all(up.join("pages")).unwrap();
    let m = json!({"hash": h, "dir": r"Z:\gone\uploads\e9c941d06491bb9d", "file": "a.pdf", "source": "ab5a2a_a.pdf", "pages": 1});
    std::fs::write(up.join("manifest.json"), m.to_string()).unwrap();
    std::fs::write(up.join("pages").join("001.md"), "ECE arrear").unwrap();
    std::fs::write(up.join("ab5a2a_a.pdf"), b"%PDF").unwrap();
    let mut s = Settings::default();
    s.paths.uploads_dir = base.join("uploads").display().to_string();
    let s = Arc::new(s);
    let index = Arc::new(Index::open(&base.join("index.sqlite").display().to_string(), "", "").unwrap());
    let ing = Ingestor::new(s.clone(), LlmClient::new(s.clone()), index);
    let work = base.join("work");
    ing.link_into_workspace(&m, &work).unwrap();
    assert_eq!(std::fs::read_to_string(work.join("docs").join(h).join("pages").join("001.md")).unwrap(), "ECE arrear");
    assert!(work.join("docs").join(h).join("ab5a2a_a.pdf").is_file());
    let _ = std::fs::remove_dir_all(&base);
}

/// Chat t_d14eb660ae (2026-11-25): one picture, uploaded again while its first ingest was still running, was kept twice
/// in its hash folder ("8f6e51_x.jpg" and "0f1874_x.jpg"), so the model saw two identical attachments.
#[tokio::test]
async fn same_upload_twice_keeps_one_original() {
    let base = std::env::temp_dir().join(format!("arc-dup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let inc = base.join("incoming");
    std::fs::create_dir_all(&inc).unwrap();
    for p in ["aaaaaa", "bbbbbb"] {
        std::fs::write(inc.join(format!("{p}_note.txt")), "Photosynthesis makes food in leaves.").unwrap();
    }
    let mut s = Settings::default();
    s.paths.uploads_dir = base.join("uploads").display().to_string();
    let s = Arc::new(s);
    let index = Arc::new(Index::open(&base.join("index.sqlite").display().to_string(), "", "").unwrap());
    let ing = Ingestor::new(s.clone(), LlmClient::new(s.clone()), index);
    let top = |d: &Path| {
        let mut f: Vec<String> = std::fs::read_dir(d).unwrap().flatten().filter(|e| e.path().is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        f.sort();
        f
    };
    let h = file_hash(&inc.join("aaaaaa_note.txt")).unwrap();
    let dir = base.join("uploads").join(&h);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cccccc_note.txt"), "Photosynthesis makes food in leaves.").unwrap(); // a copy from before the fix
    let m = ing.ingest(&inc.join("aaaaaa_note.txt"), "owner", "t", false).await.unwrap();
    assert_eq!(m["source"], "note.txt");
    assert_eq!(top(&dir), ["full.md", "manifest.json", "note.txt"]);
    // the second upload arrives before the first one's manifest exists (the first ingest took 391 s)
    std::fs::remove_file(dir.join("manifest.json")).unwrap();
    let m = ing.ingest(&inc.join("bbbbbb_note.txt"), "owner", "t", false).await.unwrap();
    assert_eq!(m["source"], "note.txt");
    assert_eq!(top(&dir), ["full.md", "manifest.json", "note.txt"]);
    // an old folder that still holds a second copy loses it on the next (cached) upload
    std::fs::write(dir.join("dddddd_note.txt"), "Photosynthesis makes food in leaves.").unwrap();
    ing.ingest(&inc.join("aaaaaa_note.txt"), "owner", "t", false).await.unwrap();
    assert_eq!(top(&dir), ["full.md", "manifest.json", "note.txt"]);
    let work = base.join("work");
    ing.link_into_workspace(&m, &work).unwrap();
    assert_eq!(top(&work.join("docs").join(&h)), ["full.md", "manifest.json", "note.txt"]);
    let _ = std::fs::remove_dir_all(&base);
}

/// GH2-08-11: an .eml upload becomes its header lines and the decoded plain body
#[test]
fn eml_header_and_decoded_body() {
    let raw = "From: Ravi <r@x.in>\r\nTo: a@b.in\r\nSubject: Exam\r\n date\r\nDate: Mon, 1 Dec 2026\r\nContent-Type: multipart/alternative; boundary=\"zz\"\r\n\r\n--zz\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nThe exam is on =\r\nMonday caf=C3=A9.\r\n--zz\r\nContent-Type: text/html\r\n\r\n<p>html</p>\r\n--zz--\r\n";
    let t = eml_text(raw);
    assert!(t.starts_with("From: Ravi <r@x.in>\nTo: a@b.in\nDate: Mon, 1 Dec 2026\nSubject: Exam date\n"), "{t}");
    assert!(t.ends_with("The exam is on Monday café."), "{t}");
    let h = eml_text("Subject: x\nContent-Type: text/html\n\n<b>Hi</b> &amp; bye");
    assert!(h.ends_with("Hi & bye"), "{h}");
}

/// Claude API PDF support takes "Standard PDF (no passwords/encryption)" and errors on the others: a locked PDF is refused
/// with the reason, not ingested as 0 pages (chat t_ad2287d011, 2026-11-28), and an old 0-page manifest is not a cache hit.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn locked_pdf_is_refused_with_the_reason() {
    if std::env::var_os("ARCNAVE_ROOT").is_none() && Path::new(r"D:\arcnave\harness").exists() {
        std::env::set_var("ARCNAVE_ROOT", r"D:\arcnave\harness");
    }
    let up = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("ingest");
    let base = std::env::temp_dir().join(format!("arc-ingest-locked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let inc = base.join("incoming");
    std::fs::create_dir_all(&inc).unwrap();
    std::fs::copy(up.join("locked.pdf"), inc.join("a1b2c3_statement.pdf")).unwrap();
    std::fs::write(inc.join("d4e5f6_broken.pdf"), b"%PDF-1.4\nnot really a pdf").unwrap();
    let mut s = Settings::default();
    s.paths.uploads_dir = base.join("uploads").display().to_string();
    let s = Arc::new(s);
    let index = Arc::new(Index::open(&base.join("index.sqlite").display().to_string(), "", "").unwrap());
    let ing = Ingestor::new(s.clone(), LlmClient::new(s.clone()), index);
    // a manifest left by the old behaviour (0 pages, "done") must not be served from the cache
    let h = file_hash(&inc.join("a1b2c3_statement.pdf")).unwrap();
    let dir = base.join("uploads").join(&h);
    std::fs::create_dir_all(dir.join("pages")).unwrap();
    std::fs::write(dir.join("manifest.json"), json!({"file": "statement.pdf", "source": "statement.pdf", "hash": h, "pages": 0,
        "route": [], "chars": 0, "layout_text": true, "ingest_version": 3}).to_string()).unwrap();
    let e = ing.ingest(&inc.join("a1b2c3_statement.pdf"), "owner", "t", false).await.unwrap_err();
    assert_eq!(e, "UnsupportedFormat: statement.pdf is password-protected, so it cannot be read. Upload a copy without the \
                   password (open it and save or print it again as a PDF).");
    let e = ing.ingest(&inc.join("d4e5f6_broken.pdf"), "owner", "t", false).await.unwrap_err();
    assert_eq!(e, "UnsupportedFormat: broken.pdf has no pages that can be opened; it may be damaged or not a real PDF.");
    // an ordinary PDF still ingests
    std::fs::copy(up.join("two.pdf"), inc.join("aaaaaa_two.pdf")).unwrap();
    assert!(pdf_open_error(&inc.join("aaaaaa_two.pdf"), "two.pdf").is_none());
    let _ = std::fs::remove_dir_all(&base);
}
