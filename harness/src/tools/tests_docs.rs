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
        if c["args"] == json!({"path": "big.png"}) {
            assert_eq!(got, "[Image big.png: attached after this result, 2000x308 px (downscaled from original 2600x400 px), ~602 tokens; for fine detail or small targets, call read or view_pages with region=[x0, y0, x1, y1] (0-1 fractions) and zoom=2..4]");
        } else {
            assert_eq!(got, c["result"].as_str().unwrap(), "{}", c["args"]);
        }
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

#[tokio::test]
async fn page_rotation_skips_llm_for_text_route_pages() {
    let base = std::env::temp_dir().join(format!("arc-rot-skip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let wd = base.join("wd");
    std::fs::create_dir_all(&wd).unwrap();
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    s.ingest.auto_rotate = true;
    // Unreachable LLM URL: if page_rotation attempted an LLM call, it would fail/block instead of fast-returning 0.
    s.llm.base_url = "http://127.0.0.1:9/v1".into();
    s.llm.max_retries = 0;
    let s = Arc::new(s);
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    let mut ctx = ToolContext::new(s.clone(), sb, "rot1");
    ctx.llm = Some(crate::llm::LlmClient::new(s));
    let man = json!({"route": ["text", "image"]});
    let deg = docs::page_rotation(&ctx, &wd.join("nonexistent.pdf"), &man, 1).await;
    assert_eq!(deg, 0, "digital text-route page must skip VLM rotation check immediately");
}

#[tokio::test]
async fn read_high_res_image_reports_original_size_and_supports_region_zoom() {
    let base = std::env::temp_dir().join(format!("arc-hires-img-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let wd = base.join("wd");
    std::fs::create_dir_all(&wd).unwrap();
    // Create a 3200x1000 PNG (> max_edge 2000)
    let img_path = wd.join("wide.png");
    image::RgbImage::new(3200, 1000).save(&img_path).unwrap();
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    s.ingest.scan_route = "image".into();
    s.ingest.auto_rotate = false;
    let s = Arc::new(s);
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    let ctx = ToolContext::new(s.clone(), sb, "hires1");
    let reg = default_registry();

    // Full read reports original dimensions and region/zoom hint
    let full = reg.call("read", &ctx, json!({"path": "wide.png"})).await;
    assert!(full.contains("original 3200x1000 px"), "full={full}");
    assert!(full.contains("region=[x0, y0, x1, y1]"), "full={full}");

    // Cropped + zoomed read reports exact original pixel bounds
    ctx.state.lock().unwrap().attach_images.clear();
    let cropped = reg.call("read", &ctx, json!({"path": "wide.png", "region": [0.25, 0.2, 0.5, 0.8], "zoom": 2.0})).await;
    assert!(cropped.contains("crop x=800..1600, y=200..800 of original 3200x1000 px"), "cropped={cropped}");
    let _ = std::fs::remove_dir_all(&base);
}

/// A 1212x720 RGBA photo-like PNG (gradients with grain, a transparent strip on the left), over 1 MB as PNG: the
/// shape of the screenshot
/// that hung DashScope.
fn noisy_rgba_png(w: u32, h: u32) -> Vec<u8> {
    let mut seed: u32 = 12345;
    let im = image::RgbaImage::from_fn(w, h, |x, y| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        let n = (seed >> 27) as u8; // 0..31 of grain over smooth gradients, like a photo or a rendered chart
        let v = ((x * 200 / w) as u8).wrapping_add(n);
        image::Rgba([v, ((y * 200 / h) as u8).wrapping_add(n), 255 - v, if x < 10 { 0 } else { 255 }])
    });
    let mut buf = std::io::Cursor::new(vec![]);
    im.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

#[test]
fn compact_image_reencodes_heavy_png_as_jpeg_and_keeps_size() {
    let png = noisy_rgba_png(1212, 720);
    assert!(png.len() > 1_000_000, "fixture should be heavy: {}", png.len());
    let (b, m) = docs::compact_image(png.clone(), "image/png", 150_000);
    assert_eq!(m, "image/jpeg");
    assert!(b.len() < png.len() / 2, "{} vs {}", b.len(), png.len());
    assert_eq!(docs::image_size(&b), (1212, 720)); // pixels unchanged -> token estimate unchanged
    // transparent pixels were composited onto white, not black
    let px = image::load_from_memory(&b).unwrap().to_rgb8().get_pixel(2, 2).0;
    assert!(px.iter().all(|c| *c > 200), "{px:?}");
    // off switch and small images: untouched
    let (b0, m0) = docs::compact_image(png.clone(), "image/png", 0);
    assert!(b0 == png && m0 == "image/png");
    let small = std::fs::read(fixture_dir().join("red.png")).unwrap();
    let (b1, m1) = docs::compact_image(small.clone(), "image/png", 150_000);
    assert!(b1 == small && m1 == "image/png");
}

#[test]
fn compact_image_keeps_png_when_png_is_smaller() {
    // line art: flat white with a few black lines; PNG beats JPEG, so even over the threshold the PNG stays
    let im = image::RgbImage::from_fn(1212, 720, |x, y| if x % 200 == 0 || y % 150 == 0 { image::Rgb([0, 0, 0]) } else { image::Rgb([255, 255, 255]) });
    let mut buf = std::io::Cursor::new(vec![]);
    im.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    let png = buf.into_inner();
    let (b, m) = docs::compact_image(png.clone(), "image/png", 100);
    assert_eq!(m, "image/png");
    assert!(b == png);
    // bytes that do not decode are passed through
    let (b, m) = docs::compact_image(vec![1u8; 500], "application/octet-stream", 100);
    assert!(b == vec![1u8; 500] && m == "application/octet-stream");
}

#[tokio::test]
async fn read_attaches_heavy_png_under_long_side_as_compact_jpeg() {
    let base = std::env::temp_dir().join(format!("arc-compact-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let wd = base.join("wd");
    std::fs::create_dir_all(&wd).unwrap();
    let png = noisy_rgba_png(1212, 720);
    std::fs::write(wd.join("shot.png"), &png).unwrap();
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    s.ingest.scan_route = "image".into();
    let s = Arc::new(s);
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    let ctx = ToolContext::new(s.clone(), sb, "compact1");
    let reg = default_registry();
    let r = reg.call("read", &ctx, json!({"path": "shot.png"})).await;
    assert!(r.contains("1212x720"), "{r}");
    let st = ctx.state.lock().unwrap();
    let a = st.attach_images.last().expect("an image is attached");
    assert_eq!(a.mime, "image/jpeg");
    assert!(a.data.len() < png.len() / 2, "{} vs {}", a.data.len(), png.len());
    assert_eq!(docs::image_size(&a.data), (1212, 720));
    assert_eq!(a.tokens, docs::image_tokens(1212, 720, s.llm.image_max_tokens));
    drop(st);
    let _ = std::fs::remove_dir_all(&base);
}
