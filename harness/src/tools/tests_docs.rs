use super::*;
use crate::config::Settings;
use crate::sandbox::Sandbox;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_docs.json")).unwrap()
}

fn fixture_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("docs")
}

#[test]
fn helpers_match_python() {
    let g = golden();
    for c in g["pages"].as_array().unwrap() {
        match docs::parse_pages(&c["in"]) {
            Ok(v) => assert_eq!(json!(v), c["out"], "{}", c["in"]),
            Err(_) => assert!(c.get("error").is_some(), "{} should fail", c["in"]),
        }
    }
    for c in g["regions"].as_array().unwrap() {
        match docs::parse_region(&c["in"]) {
            Ok(v) => assert_eq!(json!(v.map(|r| r.to_vec())), c["out"], "{}", c["in"]),
            Err(_) => assert!(c.get("error").is_some(), "{} should fail", c["in"]),
        }
    }
    for c in g["labels"].as_array().unwrap() {
        let r: Option<[f64; 4]> = c["region"].as_array().map(|a| [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap(), a[3].as_f64().unwrap()]);
        assert_eq!(docs::view_label(c["base"].as_str().unwrap(), r.as_ref(), c["zoom"].as_f64().unwrap(), c["rotate"].as_i64().unwrap()),
                   c["out"].as_str().unwrap());
    }
    for c in g["sizes"].as_array().unwrap() {
        let d = std::fs::read(fixture_dir().join(c["file"].as_str().unwrap())).unwrap();
        let (w, h) = docs::image_size(&d);
        assert_eq!(json!([w, h]), c["size"]);
        assert_eq!(docs::image_mime(&d), c["mime"].as_str().unwrap());
    }
    for c in g["tokens"].as_array().unwrap() {
        assert_eq!(docs::image_tokens(c["w"].as_u64().unwrap() as u32, c["h"].as_u64().unwrap() as u32, 0), c["t"].as_i64().unwrap());
    }
    for c in g["tamil"].as_array().unwrap() {
        assert_eq!(docs::repair_tamil(c["in"].as_str().unwrap()), c["out"].as_str().unwrap());
    }
    for c in g["ranges"].as_array().unwrap() {
        let p: Vec<i64> = c["in"].as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect();
        assert_eq!(docs::ranges(&p), c["out"].as_str().unwrap());
    }
}

#[tokio::test]
async fn view_pages_matches_python() {
    // the harness's own folder, so poppler is found where the desktop app ships it (D:\arcnave\tools\poppler)
    if Path::new(r"D:\arcnave\harness").exists() && std::env::var_os("ARCNAVE_ROOT").is_none() {
        std::env::set_var("ARCNAVE_ROOT", r"D:\arcnave\harness");
    }
    if docs::pdf_page_count(&fixture_dir().join("two.pdf")) == 0 {
        eprintln!("poppler not found; skipped");
        return;
    }
    let g = golden();
    let base = std::env::temp_dir().join(format!("arc-docs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let wd = base.join("wd");
    std::fs::create_dir_all(&wd).unwrap();
    for e in std::fs::read_dir(fixture_dir()).unwrap().flatten() {
        std::fs::copy(e.path(), wd.join(e.file_name())).unwrap();
    }
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    s.ingest.scan_route = "image".into();
    let s = Arc::new(s);
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    let wds = sb.workdir.clone();
    let ctx = ToolContext::new(s.clone(), sb, "d1");
    let reg = default_registry();
    assert_eq!(reg.get("view_pages").unwrap().schema(&s, None), g["schema"]);
    for c in g["calls"].as_array().unwrap() {
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).attach_images.clear();
        let got = reg.call("view_pages", &ctx, c["args"].clone()).await.replace(&wds, "<WD>");
        assert_eq!(got, c["result"].as_str().unwrap(), "{}", c["args"]);
        let att: Vec<Value> = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).attach_images.iter().map(|a| {
            let (w, h) = docs::image_size(&a.data);
            json!({"mime": a.mime, "label": a.label, "tokens": a.tokens, "size": [w, h]})
        }).collect();
        assert_eq!(json!(att), c["attached"], "{}", c["args"]);
    }
    // read() on a PDF with scan_route image goes the same way
    let r = reg.call("read", &ctx, json!({"path": "two.pdf", "pages": "2"})).await;
    assert!(r.starts_with("[two.pdf: pages 2 of 2. 1 page image(s) attached"), "{r}");
    let r = reg.call("read", &ctx, json!({"path": "eleven.pdf"})).await;
    assert!(r.starts_with("[error] eleven.pdf has 11 pages. A PDF over 10 pages is read in ranges"), "{r}");
}

#[test]
fn prepare_image_rotates_crops_and_flattens() {
    let d = std::fs::read(fixture_dir().join("red.png")).unwrap();
    let (b, m, _) = docs::prepare_image(&d, 2000, 90, None, 1.0, 0).unwrap();
    assert_eq!((m.as_str(), docs::image_size(&b)), ("image/png", (120, 300)));
    let (b, _, _) = docs::prepare_image(&d, 2000, 0, Some(&[0.0, 0.0, 0.5, 0.5]), 2.0, 0).unwrap();
    assert_eq!(docs::image_size(&b), (300, 120)); // half each way, enlarged 2x
    let (b, m, _) = docs::prepare_image(&d, 2000, 0, None, 1.0, 10).unwrap(); // over max_bytes: JPEG
    assert_eq!((m.as_str(), docs::image_size(&b)), ("image/jpeg", (300, 120)));
    let (b2, m2, _) = docs::prepare_image(&d, 2000, 0, None, 1.0, 0).unwrap(); // no change: same bytes
    assert_eq!((m2.as_str(), b2 == d), ("image/png", true));
}
