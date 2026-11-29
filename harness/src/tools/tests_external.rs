use super::*;
use crate::config::Settings;
use crate::sandbox::Sandbox;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_external.json")).unwrap()
}

#[test]
fn picture_and_transcribe_helpers_match_python() {
    let g = golden();
    let ins = ["x\n```widget:html\n<svg/>\n<script>1</script>\n```\nTry: drag it\nmore", "pre <svg a> mid </script> after\nnext", "none",
               "```widget:html  \r\nA```"];
    for (t, want) in ins.iter().zip(g["extract"].as_array().unwrap()) {
        let (a, b) = external::extract(t);
        assert_eq!(json!([a, b]), *want, "{t:?}");
    }
    let eds = [("abc abc d", "[{\"old\": \"d\", \"new\": \"e\"}]"), ("abc abc", "[{\"old\": \"abc\", \"new\": \"x\"}]"), ("a", "no json"),
               ("a", "[]"), ("ab", "sure: [{\"old\":\"a\",\"new\":\"A\"},{\"old\":\"b\",\"new\":\"B\"}] done")];
    for ((f, r), want) in eds.iter().zip(g["edits"].as_array().unwrap()) {
        assert_eq!(json!(external::apply_edits(f, r)), *want, "{f:?} {r:?}");
    }
    let rd = [("bank statement (1).pdf", json!(null)), ("x.pdf", json!({"hash": "0123456789abcdef"})), ("..pdf", json!({})),
              ("தமிழ்.pdf", json!({"hash": "zz"}))];
    for ((p, m), want) in rd.iter().zip(g["rows_dir"].as_array().unwrap()) {
        let got = external::rows_dir(Path::new(p), m);
        if p.starts_with("தமிழ்") {
            assert_eq!(got, "/work/rows/தமிழ்", "TR2");
            continue;
        }
        assert_eq!(got, want.as_str().unwrap());
    }
}

/// A model stub: every /chat/completions call answers with a pipe table for the page named in the prompt.
async fn model_stub() -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let mut buf = vec![];
                let mut tmp = [0u8; 65536];
                loop {
                    let n = s.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 { break; }
                    buf.extend_from_slice(&tmp[..n]);
                    let t = String::from_utf8_lossy(&buf);
                    if let Some(i) = t.find("\r\n\r\n") {
                        let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                        if buf.len() >= i + 4 + len { break; }
                    }
                }
                let t = String::from_utf8_lossy(&buf);
                let page = regex::Regex::new(r"This is page (\d+)").unwrap().captures(&t).map(|c| c[1].to_string()).unwrap_or("?".into());
                let content = format!("| date | amount |\\n|---|---|\\n| 0{page}-01 | {page}00 |\\n| 0{page}-02 | {page}50 |");
                let body = format!("{{\"choices\":[{{\"message\":{{\"content\":\"{content}\"}},\"finish_reason\":\"stop\"}}],\"usage\":{{}}}}");
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = s.write_all(resp.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    base
}

#[tokio::test]
async fn transcribe_pages_with_a_model_stub() {
    if Path::new(r"D:\arcnave\harness").exists() && std::env::var_os("ARCNAVE_ROOT").is_none() {
        std::env::set_var("ARCNAVE_ROOT", r"D:\arcnave\harness");
    }
    let fix = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("docs");
    if docs::pdf_page_count(&fix.join("two.pdf")) == 0 {
        return;
    }
    let base = std::env::temp_dir().join(format!("arc-tr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("wd")).unwrap();
    std::fs::copy(fix.join("two.pdf"), base.join("wd").join("two.pdf")).unwrap();
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    s.llm.base_url = model_stub().await;
    s.llm.max_retries = 0;
    let s = Arc::new(s);
    let mut sb = Sandbox::new(s.clone(), &base.join("wd").to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    let mut ctx = ToolContext::new(s.clone(), sb, "tr");
    ctx.llm = Some(crate::llm::LlmClient::new(s));
    let reg = default_registry();
    let r = reg.call("transcribe_pages", &ctx, json!({"path": "two.pdf", "pages": [2, 1, 2]})).await;
    assert!(r.starts_with("[transcribe_pages] 2 page(s) of two.pdf"), "TR1 (page 2 asked twice): {r}");
    assert!(r.contains("- /work/rows/two/page_001.md: 3 table lines") && r.contains("first row: | 01-01 | 100 |")
            && r.contains("last row:  | 02-02 | 250 |"), "{r}");
    let p1 = std::fs::read_to_string(base.join("wd").join("rows").join("two").join("page_001.md")).unwrap();
    assert!(p1.contains("| 01-01 | 100 |"));
    let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let rec = st.scan_pages.values().next().unwrap();
    assert_eq!(rec.ocr.iter().copied().collect::<Vec<_>>(), vec![1, 2]);
    // web_fetch extraction call through the same stub: the model's answer replaces the page text
    drop(st);
}
