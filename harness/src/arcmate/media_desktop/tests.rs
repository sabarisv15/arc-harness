//! Unit / local-integration tests for the media_desktop area. Tests that need a system binary (Xvfb, soffice,
//! espeak-ng, node+playwright, faster-whisper) skip with a note when it is missing.

use super::*;
use serde_json::json;
use std::time::Duration;

fn tmp(tag: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("arcmate-md-{tag}-{}", rand_token()));
    let (home, ws) = (base.join("home"), base.join("ws"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&ws).unwrap();
    (home, ws)
}

fn args(v: Value) -> Args {
    v.as_object().unwrap().clone()
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(30)).build().unwrap()
}

async fn get(url: &str) -> (u16, String) {
    let r = http().get(url).send().await.unwrap();
    (r.status().as_u16(), r.text().await.unwrap_or_default())
}

fn jv(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or_else(|_| panic!("not json: {s}"))
}

// ------------------------------------------------------------------ registration

#[test]
fn tools_are_registered_with_object_schemas() {
    let t = all_tools();
    let names: Vec<&str> = t.iter().map(|x| x.name.as_str()).collect();
    for n in ["site_deploy", "site_status", "port_expose", "doc_render", "computer", "handoff", "local_browser", "media_generate", "speech",
              "phone", "browser_session", "workspace_snapshot"] {
        assert!(names.contains(&n), "{n} missing");
    }
    assert!(t.iter().all(|x| x.parameters["type"] == "object"));
    assert!(t.iter().find(|x| x.name == "site_deploy").unwrap().consequential);
    // token budget: all schemas together stay small
    let total: usize = t.iter().map(|x| x.description.len() + x.parameters.to_string().len()).sum();
    assert!(total < 9000, "schemas too large: {total}");
}

// ------------------------------------------------------------------ 18 + 80 deploy

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn static_deploy_versions_preview_and_rollback() {
    let (home, ws) = tmp("static");
    let site = ws.join("site");
    std::fs::create_dir_all(site.join("css")).unwrap();
    std::fs::write(site.join("index.html"), "<h1>v-one</h1>").unwrap();
    std::fs::write(site.join("css/a.css"), "body{}").unwrap();
    let cx = Cx::local(&home, &ws);
    let r = jv(&deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "demo", "dir": "site"}))).await.unwrap());
    assert_eq!(r["version"], 1);
    assert_eq!(r["kind"], "static");
    let url = r["url"].as_str().unwrap().to_string();
    assert_eq!(get(&url).await, (200, "<h1>v-one</h1>".into()));
    assert_eq!(get(&format!("{url}css/a.css")).await.0, 200);
    assert_eq!(get(&format!("{url}../demo/%2e%2e/x")).await.0 / 100, 4);
    std::fs::write(site.join("index.html"), "<h1>v-two</h1>").unwrap();
    let r2 = jv(&deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "demo", "dir": "site", "note": "second"}))).await.unwrap());
    assert_eq!(r2["version"], 2);
    assert_eq!(get(&url).await.1, "<h1>v-two</h1>");
    // immutable preview of v1
    assert_eq!(get(&format!("{url}v1/")).await.1, "<h1>v-one</h1>");
    let rb = jv(&deploy::run(cx.clone(), args(json!({"action": "rollback", "name": "demo", "version": 1}))).await.unwrap());
    assert_eq!(rb["current"], 1);
    assert_eq!(get(&url).await.1, "<h1>v-one</h1>");
    let l = jv(&deploy::status(cx.clone(), args(json!({"action": "versions", "name": "demo"}))).await.unwrap());
    assert_eq!(l["versions"].as_array().unwrap().len(), 2);
    // bad names and a folder without index.html are refused
    assert!(deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "Bad Name", "dir": "site"}))).await.is_err());
    std::fs::create_dir_all(ws.join("empty")).unwrap();
    assert!(deploy::run(cx, args(json!({"action": "deploy", "name": "e", "dir": "empty", "kind": "static"}))).await.is_err());
}

const APP_PY: &str = r#"
import os, http.server
MSG = open("msg.txt").read().strip()
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = ("%s|secret=%s|path=%s|base=%s" % (MSG, os.environ.get("API_KEY", ""), self.path, os.environ.get("BASE_PATH", ""))).encode()
        self.send_response(200); self.send_header("content-type", "text/plain"); self.send_header("x-app", "1"); self.end_headers(); self.wfile.write(body)
    def do_POST(self):
        n = int(self.headers.get("content-length", 0)); data = self.rfile.read(n)
        self.send_response(201); self.end_headers(); self.wfile.write(b"got:" + data)
    def log_message(self, *a): pass
http.server.HTTPServer(("127.0.0.1", int(os.environ["PORT"])), H).serve_forever()
"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backend_app_with_secrets_redeploy_and_rollback() {
    let (home, ws) = tmp("app");
    let app = ws.join("api");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.py"), APP_PY).unwrap();
    std::fs::write(app.join("msg.txt"), "hello-v1").unwrap();
    let cx = Cx::local(&home, &ws);
    let sr = deploy::run(cx.clone(), args(json!({"action": "set_secret", "name": "api", "key": "API_KEY", "value": "s3cr3t-value"}))).await.unwrap();
    assert!(!sr.contains("s3cr3t-value"), "secret leaked in output");
    let r = jv(&deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "api", "dir": "api"}))).await.unwrap());
    assert_eq!(r["kind"], "app", "{r}");
    assert!(!r.to_string().contains("s3cr3t-value"));
    let url = r["url"].as_str().unwrap().to_string();
    let (code, body) = get(&format!("{url}items?q=1")).await;
    assert_eq!(code, 200);
    assert_eq!(body, "hello-v1|secret=s3cr3t-value|path=/items?q=1|base=/apps/api");
    let p = http().post(&url).body("abc").send().await.unwrap();
    assert_eq!(p.status().as_u16(), 201);
    assert_eq!(p.text().await.unwrap(), "got:abc");
    // secret listing shows keys only
    let ks = deploy::status(cx.clone(), args(json!({"action": "secrets", "name": "api"}))).await.unwrap();
    assert!(ks.contains("API_KEY") && !ks.contains("s3cr3t"));
    let c = deploy::status(cx.clone(), args(json!({"action": "check", "name": "api"}))).await.unwrap();
    assert!(c.contains("secret=***") && !c.contains("s3cr3t"), "{c}");
    // redeploy
    std::fs::write(app.join("msg.txt"), "hello-v2").unwrap();
    let r2 = jv(&deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "api", "dir": "api"}))).await.unwrap());
    assert_eq!(r2["version"], 2);
    assert!(get(&url).await.1.starts_with("hello-v2"));
    // a broken version does not take the site down
    std::fs::write(app.join("app.py"), "import sys; sys.exit(3)").unwrap();
    let e = deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "api", "dir": "api"}))).await.unwrap_err();
    assert!(e.contains("still serving v2"), "{e}");
    assert!(get(&url).await.1.starts_with("hello-v2"));
    // rollback to v1
    deploy::run(cx.clone(), args(json!({"action": "rollback", "name": "api", "version": 1}))).await.unwrap();
    assert!(get(&url).await.1.starts_with("hello-v1"));
    let st = host::for_cx(&cx).await.unwrap();
    assert!(deploy::stop_app(&st, "api").await);
    assert_eq!(get(&url).await.0, 503);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn external_publish_adapter() {
    let (home, ws) = tmp("pub");
    std::fs::create_dir_all(ws.join("s")).unwrap();
    std::fs::write(ws.join("s/index.html"), "x").unwrap();
    let st = host::ensure(&home).await.unwrap();
    std::env::set_var("ARCMATE_DEPLOY_CMD", "echo uploading $0; echo https://example.test/$0/");
    let r = deploy::deploy(&st, "pubsite", &ws.join("s"), None, None, "", None).await.unwrap();
    std::env::remove_var("ARCMATE_DEPLOY_CMD");
    assert_eq!(r["public_url"], "https://example.test/pubsite/");
}

// ------------------------------------------------------------------ 74 ports

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exposed_port_preview_url() {
    let (home, ws) = tmp("ports");
    std::fs::write(ws.join("hello.txt"), "port-ok").unwrap();
    let port = deploy::free_port();
    let mut srv = tokio::process::Command::new("python3").args(["-m", "http.server", &port.to_string(), "--bind", "127.0.0.1"])
        .current_dir(&ws).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true).spawn().unwrap();
    for _ in 0..50 {
        if ports::listening(port).await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let cx = Cx::local(&home, &ws);
    let r = jv(&ports::run(cx.clone(), args(json!({"action": "expose", "port": port, "label": "dev"}))).await.unwrap());
    assert_eq!(r["listening"], true);
    let url = r["url"].as_str().unwrap();
    assert_eq!(get(&format!("{url}hello.txt")).await, (200, "port-ok".into()));
    // a port that was not exposed is not reachable through the host
    let st = host::for_cx(&cx).await.unwrap();
    assert_eq!(get(&format!("{}/p/1/", st.base())).await.0, 404);
    let l = jv(&ports::run(cx.clone(), args(json!({"action": "list"}))).await.unwrap());
    assert_eq!(l["ports"][0]["port"], port);
    ports::run(cx.clone(), args(json!({"action": "unexpose", "port": port}))).await.unwrap();
    assert_eq!(get(&format!("{url}hello.txt")).await.0, 404);
    let _ = srv.kill().await;
}

// ------------------------------------------------------------------ 19 render

fn make_pptx(p: &Path) -> bool {
    let py = format!(r#"
from pptx import Presentation
pr = Presentation()
for t in ["Alpha slide", "Beta slide"]:
    s = pr.slides.add_slide(pr.slide_layouts[1]); s.shapes.title.text = t
pr.save({:?})
"#, p.display().to_string());
    std::process::Command::new("python3").args(["-c", &py]).status().map(|s| s.success()).unwrap_or(false)
}

#[test]
fn page_spec_parsing() {
    assert_eq!(render::parse_pages(Some(&json!("1-3,5")), 10), vec![1, 2, 3, 5]);
    assert_eq!(render::parse_pages(Some(&json!("4-")), 6), vec![4, 5, 6]);
    assert_eq!(render::parse_pages(None, 3), vec![1, 2, 3]);
    assert_eq!(render::parse_pages(Some(&json!([2, 9])), 3), vec![2]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn render_pptx_slides_with_vision_and_text_fallback() {
    if !which("soffice") || !which("pdftoppm") {
        eprintln!("skip: soffice/pdftoppm missing");
        return;
    }
    let (home, ws) = tmp("render");
    if !make_pptx(&ws.join("deck.pptx")) {
        eprintln!("skip: python-pptx missing");
        return;
    }
    let mut cx = Cx::local(&home, &ws);
    let r = render::run(cx.clone(), args(json!({"path": "deck.pptx"}))).await.unwrap();
    assert!(r.starts_with("2 slides total"), "{r}");
    assert_eq!(r.matches("[[image:").count(), 2);
    let png = r.lines().find_map(|l| l.strip_prefix("[[image:").map(|x| x.trim_end_matches("]]").to_string())).unwrap();
    let im = image::open(&png).unwrap();
    assert!(im.width() > 500 && im.height() > 300);
    assert!(r.contains("Alpha slide"));
    cx.vision = false;
    let t = render::run(cx, args(json!({"path": "deck.pptx", "pages": "2"}))).await.unwrap();
    assert!(!t.contains("[[image:") && t.contains("Beta slide") && t.contains("no vision"), "{t}");
}

// ------------------------------------------------------------------ 20 desktop + handoff

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn virtual_desktop_actions_screenshot_and_share_stream() {
    if !which("Xvfb") || !which("xdotool") || !which("import") {
        eprintln!("skip: Xvfb/xdotool/imagemagick missing");
        return;
    }
    let (home, ws) = tmp("desk");
    let cx = Cx::local(&home, &ws);
    let r = jv(&desktop::run(cx.clone(), args(json!({"action": "start", "width": 1600, "height": 900}))).await.unwrap());
    let d = r["display"].as_str().unwrap().to_string();
    desktop::run(cx.clone(), args(json!({"action": "launch", "cmd": "xmessage -name arcmsg -center hello-desktop"}))).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let s = desktop::run(cx.clone(), args(json!({"action": "screenshot"}))).await.unwrap();
    assert!(s.contains("1280x720") && s.contains("[[image:"), "{s}");
    // coordinates are scaled back to the 1600 px screen
    desktop::run(cx.clone(), args(json!({"action": "move", "x": 640, "y": 360}))).await.unwrap();
    let c = desktop::run(cx.clone(), args(json!({"action": "cursor"}))).await.unwrap();
    assert!(c.contains("x:800 y:450"), "{c}");
    let w = desktop::run(cx.clone(), args(json!({"action": "windows"}))).await.unwrap();
    assert!(w.contains("arcmsg") || w.contains("xmessage"), "{w}");
    desktop::run(cx.clone(), args(json!({"action": "key", "key": "Return"}))).await.unwrap();
    // share: view-only MJPEG stream
    let sh = jv(&desktop::run(cx.clone(), args(json!({"action": "share"}))).await.unwrap());
    let url = sh["view_url"].as_str().unwrap().to_string();
    let mut resp = http().get(&url).send().await.unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    assert!(resp.headers()["content-type"].to_str().unwrap().starts_with("multipart/x-mixed-replace"));
    let chunk = resp.chunk().await.unwrap().unwrap();
    assert!(chunk.starts_with(b"--frame"));
    drop(resp);
    let bad = url.replace("k=", "k=x");
    assert_eq!(get(&bad).await.0, 403);
    // view-only key cannot send input
    let inp = url.replace("/stream?", "/input?");
    let r = http().post(&inp).body(r#"{"action":"key","key":"a"}"#).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
    // a handoff on this display unlocks input
    let h = jv(&handoff::run(cx.clone(), args(json!({"action": "start", "kind": "login", "reason": "sign in to example"}))).await.unwrap());
    let hurl = h["url"].as_str().unwrap().to_string();
    let (code, page) = get(&hurl).await;
    assert_eq!(code, 200);
    assert!(page.contains(&format!("/desktop/{d}/stream")) && page.contains("sign in to example"));
    let key = hurl.split("k=").nth(1).unwrap();
    let st = host::for_cx(&cx).await.unwrap();
    let r = http().post(format!("{}/desktop/{d}/input?k={key}", st.base())).body(r#"{"action":"move","x":10,"y":20}"#).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    let c = desktop::run(cx.clone(), args(json!({"action": "cursor"}))).await.unwrap();
    assert!(c.contains("x:10 y:20"), "{c}");
    // user presses Done -> wait returns
    let id = h["id"].as_str().unwrap().to_string();
    let r = http().post(format!("{}/handoff/{id}/done?k={key}", st.base())).body("note=logged+in").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    let w = jv(&handoff::run(cx.clone(), args(json!({"action": "wait", "id": id, "timeout_s": 5}))).await.unwrap());
    assert_eq!(w["status"], "done");
    assert_eq!(w["note"], "logged in");
    assert!(desktop::stop(&home));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn handoff_without_desktop_keys_and_timeout() {
    let (home, ws) = tmp("hand");
    let cx = Cx::local(&home, &ws);
    let h = jv(&handoff::run(cx.clone(), args(json!({"action": "start", "kind": "2fa", "reason": "code"}))).await.unwrap());
    let id = h["id"].as_str().unwrap().to_string();
    let url = h["url"].as_str().unwrap().to_string();
    assert_eq!(get(&url.replace("k=", "k=bad")).await.0, 403);
    let w = jv(&handoff::run(cx.clone(), args(json!({"action": "wait", "id": id, "timeout_s": 1}))).await.unwrap());
    assert_eq!(w["status"], "pending");
    let st = host::for_cx(&cx).await.unwrap();
    let key = url.split("k=").nth(1).unwrap();
    http().post(format!("{}/handoff/{id}/cancel?k={key}", st.base())).send().await.unwrap();
    let s = jv(&handoff::run(cx, args(json!({"action": "status", "id": id}))).await.unwrap());
    assert_eq!(s["status"], "declined");
}

// ------------------------------------------------------------------ 21 bridge (relay protocol)

/// A fake extension: answers relay commands like background.js does.
async fn fake_client(base: String, ch: &'static str, token: String, n: usize) {
    let c = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(40)).build().unwrap();
    let _ = c.post(format!("{base}/relay/{ch}/hello?t={token}")).body(r#"{"client":"fake"}"#).send().await;
    for _ in 0..n {
        let r = c.get(format!("{base}/relay/{ch}/poll?t={token}")).send().await.unwrap();
        if r.status().as_u16() != 200 {
            continue;
        }
        let cmd: Value = r.json().await.unwrap();
        let result = match cmd["action"].as_str().unwrap() {
            "snapshot" | "navigate" => json!({"url": "https://shop.test/login", "title": "Login", "text": "Sign in",
                "elements": [{"ref": "r1", "tag": "input", "type": "password", "name": "Password"}],
                "frames": ["https://www.google.com/recaptcha/api2/anchor?k=x"]}),
            "screenshot" => json!({"png_b64": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, tiny_png())}),
            "alarm" => json!({"set": cmd["args"]["when"]}),
            a => json!({"echo": a}),
        };
        c.post(format!("{base}/relay/{ch}/result?t={token}")).body(json!({"id": cmd["id"], "ok": true, "result": result}).to_string()).send().await.unwrap();
    }
}

fn tiny_png() -> Vec<u8> {
    let im = image::RgbImage::from_pixel(4, 4, image::Rgb([200, 10, 10]));
    let mut b = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(im).write_to(&mut b, image::ImageFormat::Png).unwrap();
    b.into_inner()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_browser_bridge_relay_and_human_check_flags() {
    let (home, ws) = tmp("bridge");
    let cx = Cx::local(&home, &ws);
    let e = bridge::run(cx.clone(), args(json!({"action": "snapshot"}))).await.unwrap_err();
    assert!(e.contains("not connected"));
    let inst = jv(&bridge::run(cx.clone(), args(json!({"action": "install", "dir": "ext"}))).await.unwrap());
    let cfg: Value = serde_json::from_slice(&std::fs::read(ws.join("ext/config.json")).unwrap()).unwrap();
    assert!(ws.join("ext/manifest.json").is_file() && ws.join("ext/background.js").is_file());
    assert!(!inst.to_string().contains(cfg["token"].as_str().unwrap()), "token must not be in tool output");
    // wrong token is refused
    assert_eq!(http().get(format!("{}/relay/browser/poll?t=nope", cfg["host"].as_str().unwrap())).send().await.unwrap().status().as_u16(), 401);
    let h = tokio::spawn(fake_client(cfg["host"].as_str().unwrap().into(), "browser", cfg["token"].as_str().unwrap().into(), 3));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let st = jv(&bridge::run(cx.clone(), args(json!({"action": "status"}))).await.unwrap());
    assert_eq!(st["connected"], true);
    let snap = jv(&bridge::run(cx.clone(), args(json!({"action": "snapshot"}))).await.unwrap());
    let kinds: Vec<&str> = snap["checks"].as_array().unwrap().iter().map(|c| c["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, vec!["captcha", "login"]);
    let shot = bridge::run(cx.clone(), args(json!({"action": "screenshot"}))).await.unwrap();
    assert!(shot.contains("[[image:"));
    let t = jv(&bridge::run(cx.clone(), args(json!({"action": "tabs"}))).await.unwrap());
    assert_eq!(t["echo"], "tabs");
    h.await.unwrap();
}

#[test]
fn captcha_detection_rules() {
    use captcha::*;
    let d = detect(&["https://www.google.com/recaptcha/api2/anchor?ar=1".into()], "", &[]);
    assert!(matches!(d[0], Check::Checkbox(_)));
    let d = detect(&["https://www.google.com/recaptcha/api2/bframe".into(), "https://www.google.com/recaptcha/api2/anchor".into()], "", &[]);
    assert!(matches!(d[0], Check::Puzzle(_)));
    assert!(matches!(detect(&[], "Select all images with traffic lights", &[])[0], Check::Puzzle(_)));
    assert_eq!(detect(&[], "Pay now", &[json!({"type": "text", "autocomplete": "cc-number", "name": "Card"})]), vec![Check::Payment]);
    assert_eq!(detect(&[], "Enter the code we sent to your phone. Verification code", &[json!({"type": "tel", "name": "code"})]), vec![Check::TwoFactor]);
    assert_eq!(detect(&[], "Welcome", &[json!({"type": "password", "name": "pw"})]), vec![Check::Login]);
    assert!(detect(&[], "A normal article about robots and otpimization", &[json!({"type": "text"})]).is_empty());
}

// ------------------------------------------------------------------ 27 device

#[test]
fn phone_adb_commands() {
    assert_eq!(device::parse_hm("7:30 pm"), Some((19, 30)));
    assert_eq!(device::parse_hm("2026-12-06T06:05"), Some((6, 5)));
    assert_eq!(device::parse_hm("12:00am"), Some((0, 0)));
    assert_eq!(device::parse_hm("25:00"), None);
    let a = device::adb_args("alarm", &args(json!({"when": "06:45", "title": "gym"}))).unwrap().join(" ");
    assert!(a.contains("SET_ALARM") && a.contains("HOUR 6") && a.contains("MINUTES 45") && a.contains("'gym'"), "{a}");
    let c = device::adb_args("call", &args(json!({"to": "+91 98-765"}))).unwrap().join(" ");
    assert!(c.ends_with("tel:+9198765"));
    let s = device::adb_args("sms", &args(json!({"to": "123", "text": "it's late"}))).unwrap().join(" ");
    assert!(s.contains("smsto:123") && s.contains(r"'it'\''s late'"));
    assert!(device::adb_args("location", &args(json!({}))).is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_relay_backend() {
    let (home, ws) = tmp("phone");
    let cx = Cx::local(&home, &ws);
    let e = device::run(cx.clone(), args(json!({"action": "alarm", "when": "7:00"}))).await.unwrap_err();
    assert!(e.contains("no phone"));
    let p = jv(&device::run(cx.clone(), args(json!({"action": "pair"}))).await.unwrap());
    let txt = std::fs::read_to_string(p["pairing_file"].as_str().unwrap()).unwrap();
    let token = txt.lines().find_map(|l| l.strip_prefix("token: ")).unwrap().to_string();
    assert!(!p.to_string().contains(&token));
    let h = tokio::spawn(fake_client(p["host"].as_str().unwrap().into(), "phone", token.clone(), 2));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let r = jv(&device::run(cx.clone(), args(json!({"action": "alarm", "when": "7:00", "title": "wake"}))).await.unwrap());
    assert_eq!(r["backend"], "relay");
    assert_eq!(r["result"]["set"], "7:00");
    let s = device::run(cx.clone(), args(json!({"action": "screenshot"}))).await.unwrap();
    assert!(s.contains("[[image:"));
    h.await.unwrap();
    // the phone token also opens the voice API
    let st = host::for_cx(&cx).await.unwrap();
    let r = http().post(format!("{}/voice/tts?t={token}", st.base())).body("{}").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 400);
}

// ------------------------------------------------------------------ 22 providers + 50 voice

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_media_engines_image_tts_video() {
    if !which("convert") || !which("espeak-ng") || !which("ffmpeg") {
        eprintln!("skip: imagemagick/espeak-ng/ffmpeg missing");
        return;
    }
    let (home, ws) = tmp("media");
    let cx = Cx::local(&home, &ws);
    let r = jv(&providers::run(cx.clone(), args(json!({"kind": "image", "prompt": "A red fox at dawn", "out": "fox.png", "width": 512, "height": 512}))).await.unwrap());
    assert_eq!(r["provider"], "local");
    let im = image::open(ws.join("fox.png")).unwrap();
    assert_eq!((im.width(), im.height()), (512, 512));
    let r = jv(&providers::run(cx.clone(), args(json!({"kind": "tts", "prompt": "Hello from ArcMate", "out": "hi.wav"}))).await.unwrap());
    assert_eq!(r["ok"], true);
    assert!(std::fs::read(ws.join("hi.wav")).unwrap().starts_with(b"RIFF"));
    let r = jv(&providers::run(cx.clone(), args(json!({"kind": "video", "prompt": "Scene one | Scene two", "narration": "Two scenes.",
                                                       "seconds_per_image": 1.0, "out": "clip.mp4"}))).await.unwrap());
    assert_eq!(r["ok"], true);
    let probe = std::process::Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0"]).arg(ws.join("clip.mp4")).output().unwrap();
    let streams = String::from_utf8_lossy(&probe.stdout);
    assert!(streams.contains("video") && streams.contains("audio"), "{streams}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn command_and_openai_provider_adapters() {
    let (home, ws) = tmp("prov");
    let mut cx = Cx::local(&home, &ws);
    // a fake OpenAI-compatible images + speech endpoint
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (s, _) = l.accept().await.unwrap();
            tokio::spawn(async move {
                let svc = hyper::service::service_fn(|req: hyper::Request<hyper::body::Incoming>| async move {
                    let p = req.uri().path().to_string();
                    let auth = req.headers().get("authorization").map(|h| h.to_str().unwrap().to_string()).unwrap_or_default();
                    let body = host::body_bytes(req).await;
                    let r = if p.ends_with("/images/generations") && auth == "Bearer k-123" {
                        let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, tiny_png());
                        host::jresp(200, json!({"data": [{"b64_json": b64}]}))
                    } else if p.ends_with("/audio/speech") {
                        host::resp(200, "audio/mpeg", b"ID3fake".to_vec())
                    } else if p.ends_with("/audio/transcriptions") && String::from_utf8_lossy(&body).contains("name=\"file\"") {
                        host::jresp(200, json!({"text": "transcribed ok"}))
                    } else {
                        host::jresp(401, json!({"error": {"message": "no"}}))
                    };
                    Ok::<_, std::convert::Infallible>(r)
                });
                let _ = hyper::server::conn::http1::Builder::new().serve_connection(hyper_util::rt::TokioIo::new(s), svc).await;
            });
        }
    });
    std::env::set_var("ARCMATE_TEST_IMG_KEY", "k-123");
    let base = format!("http://127.0.0.1:{port}/v1");
    cx.cfg = json!({"providers": {
        "image": {"type": "openai", "base_url": base, "model": "img-1", "api_key_env": "ARCMATE_TEST_IMG_KEY"},
        "tts": {"type": "openai", "base_url": base, "model": "tts-1"},
        "stt": {"type": "openai", "base_url": base, "model": "stt-1"},
        "video": {"type": "command", "cmd": "printf %s {prompt} > {out}"}}});
    let r = jv(&providers::run(cx.clone(), args(json!({"kind": "image", "prompt": "x", "out": "a.png"}))).await.unwrap());
    assert_eq!(r["provider"], "openai-compatible:img-1");
    assert_eq!(image::open(ws.join("a.png")).unwrap().width(), 4);
    providers::run(cx.clone(), args(json!({"kind": "tts", "prompt": "hi", "out": "a.mp3"}))).await.unwrap();
    assert_eq!(std::fs::read(ws.join("a.mp3")).unwrap(), b"ID3fake");
    let r = jv(&voice::run(cx.clone(), args(json!({"action": "transcribe", "input": "a.mp3"}))).await.unwrap());
    assert_eq!(r["text"], "transcribed ok");
    providers::run(cx.clone(), args(json!({"kind": "video", "prompt": "it's quoted; rm -rf /", "out": "v.txt"}))).await.unwrap();
    assert_eq!(std::fs::read_to_string(ws.join("v.txt")).unwrap(), "it's quoted; rm -rf /");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn voice_round_trip_local() {
    if !which("espeak-ng") || !providers::local_stt_available() {
        eprintln!("skip: espeak-ng or faster-whisper missing");
        return;
    }
    let (home, ws) = tmp("voice");
    let cx = Cx::local(&home, &ws);
    let r = jv(&voice::run(cx.clone(), args(json!({"action": "speak", "text": "Please book a table for two at seven", "out": "say.wav"}))).await.unwrap());
    assert_eq!(r["ok"], true);
    let t = jv(&voice::run(cx.clone(), args(json!({"action": "transcribe", "input": "say.wav", "lang": "en"}))).await.unwrap());
    let text = t["text"].as_str().unwrap().to_lowercase();
    assert!(text.contains("table") && (text.contains("seven") || text.contains("7")), "{text}");
    // HTTP voice API (mobile): tts then stt
    let st = host::for_cx(&cx).await.unwrap();
    let wav = http().post(format!("{}/voice/tts?t={}", st.base(), st.token)).body(r#"{"text":"good morning"}"#).send().await.unwrap().bytes().await.unwrap();
    assert!(wav.starts_with(b"RIFF"));
    let v: Value = http().post(format!("{}/voice/stt?t={}&lang=en", st.base(), st.token)).body(wav.to_vec()).send().await.unwrap().json().await.unwrap();
    assert!(v["text"].as_str().unwrap().to_lowercase().contains("morning"), "{v}");
    assert_eq!(http().post(format!("{}/voice/stt?t=bad", st.base())).body("x").send().await.unwrap().status().as_u16(), 401);
}

// ------------------------------------------------------------------ 75 + 76 persistent browser

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn persistent_profile_cookies_upload_download_and_checks() {
    let ok = std::process::Command::new("node").args(["-e", "require('playwright')"]).env("NODE_PATH", format!("{}/node_modules:/usr/local/lib/node_modules", std::env::var("HOME").unwrap_or_default())).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        eprintln!("skip: node playwright missing");
        return;
    }
    let (home, ws) = tmp("prof");
    let site = ws.join("site");
    std::fs::create_dir_all(&site).unwrap();
    std::fs::write(site.join("index.html"), r#"<!doctype html><title>t</title><script>
if(!localStorage.seen){localStorage.seen='1';document.cookie='sid=abc; max-age=86400; path=/'}
</script><p id=s>seen</p><a href="report.csv" download>Get report</a>
<form><input type=file id=f name=upload><input type=password name=pw placeholder=Password></form>
<script>document.getElementById('f').onchange=e=>{document.getElementById('s').textContent='uploaded '+e.target.files[0].name}</script>"#).unwrap();
    std::fs::write(site.join("report.csv"), "a,b\n1,2\n").unwrap();
    std::fs::write(ws.join("cv.txt"), "my cv").unwrap();
    let cx = Cx::local(&home, &ws);
    let d = jv(&deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "web", "dir": "site"}))).await.unwrap());
    let url = d["url"].as_str().unwrap().to_string();
    let s = jv(&profile::run(cx.clone(), args(json!({"action": "open", "url": url}))).await.unwrap());
    assert_eq!(s["checks"][0]["kind"], "login", "{s}");
    let c = jv(&profile::run(cx.clone(), args(json!({"action": "cookies"}))).await.unwrap());
    assert_eq!(c["count"], 1);
    // close the browser entirely; the profile keeps the cookie
    profile::run(cx.clone(), args(json!({"action": "close"}))).await.unwrap();
    let c = jv(&profile::run(cx.clone(), args(json!({"action": "cookies"}))).await.unwrap());
    assert_eq!(c["count"], 1, "cookie lost across restart");
    let s = jv(&profile::run(cx.clone(), args(json!({"action": "navigate", "url": url}))).await.unwrap());
    let fref = s["elements"].as_array().unwrap().iter().find(|e| e["type"] == "file").unwrap()["ref"].as_str().unwrap().to_string();
    let up = jv(&profile::run(cx.clone(), args(json!({"action": "upload", "ref": fref, "files": ["cv.txt"]}))).await.unwrap());
    assert!(up["text"].as_str().unwrap().contains("uploaded cv.txt"), "{up}");
    let dl = jv(&profile::run(cx.clone(), args(json!({"action": "download", "text_match": "Get report"}))).await.unwrap());
    assert_eq!(std::fs::read_to_string(dl["file"].as_str().unwrap()).unwrap(), "a,b\n1,2\n");
    assert!(dl["file"].as_str().unwrap().starts_with(&ws.join("downloads").display().to_string()));
    let shot = profile::run(cx.clone(), args(json!({"action": "screenshot"}))).await.unwrap();
    assert!(shot.contains("[[image:"));
    let h = jv(&profile::run(cx.clone(), args(json!({"action": "handoff", "kind": "login", "reason": "sign in please"}))).await.unwrap());
    let (code, page) = get(h["url"].as_str().unwrap()).await;
    assert_eq!(code, 200);
    assert!(page.contains("/shot?k="));
    profile::run(cx, args(json!({"action": "close"}))).await.unwrap();
}

// ------------------------------------------------------------------ 77 snapshots

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn workspace_snapshot_diff_restore_and_undo() {
    let (home, ws) = tmp("snap");
    std::fs::create_dir_all(ws.join("src")).unwrap();
    std::fs::create_dir_all(ws.join("node_modules/x")).unwrap();
    std::fs::write(ws.join("src/a.rs"), "fn a() {}").unwrap();
    std::fs::write(ws.join("notes.md"), "v1").unwrap();
    std::fs::write(ws.join("node_modules/x/big.js"), "skip me").unwrap();
    let cx = Cx::local(&home, &ws);
    let s1 = jv(&snapshots::run(cx.clone(), args(json!({"action": "create", "label": "before refactor"}))).await.unwrap());
    assert_eq!(s1["files"], 2);
    let id = s1["id"].as_str().unwrap().to_string();
    // bash-style changes: modify, delete, add
    std::fs::write(ws.join("notes.md"), "v2 broken").unwrap();
    std::fs::remove_file(ws.join("src/a.rs")).unwrap();
    std::fs::write(ws.join("src/new.rs"), "junk").unwrap();
    let d = jv(&snapshots::run(cx.clone(), args(json!({"action": "diff", "id": id}))).await.unwrap());
    assert_eq!(d["added"], json!(["src/new.rs"]));
    assert_eq!(d["modified"], json!(["notes.md"]));
    assert_eq!(d["deleted"], json!(["src/a.rs"]));
    let r = jv(&snapshots::run(cx.clone(), args(json!({"action": "restore", "id": id}))).await.unwrap());
    assert_eq!((r["written"].as_i64(), r["removed"].as_i64()), (Some(2), Some(1)));
    assert_eq!(std::fs::read_to_string(ws.join("notes.md")).unwrap(), "v1");
    assert!(ws.join("src/a.rs").is_file() && !ws.join("src/new.rs").exists());
    assert!(ws.join("node_modules/x/big.js").is_file(), "skipped dirs are left alone");
    // undo the rollback
    let undo = r["undo"].as_str().unwrap();
    snapshots::run(cx.clone(), args(json!({"action": "restore", "id": undo}))).await.unwrap();
    assert_eq!(std::fs::read_to_string(ws.join("notes.md")).unwrap(), "v2 broken");
    // partial restore
    snapshots::run(cx.clone(), args(json!({"action": "restore", "id": id, "paths": ["notes.md"]}))).await.unwrap();
    assert_eq!(std::fs::read_to_string(ws.join("notes.md")).unwrap(), "v1");
    assert!(ws.join("src/new.rs").exists());
    let l = jv(&snapshots::run(cx, args(json!({"action": "list"}))).await.unwrap());
    assert!(l["snapshots"].as_array().unwrap().len() >= 3);
}

#[test]
fn share_guard() {
    let h = Path::new("/x/.arcmate/media_desktop");
    assert!(share_check(&h.join("deploy/api/secrets.json")).is_err());
    assert!(share_check(&h.join("host.json")).is_err());
    assert!(share_check(&h.join("relay_tokens.json")).is_err());
    assert!(share_check(&h.join("browser/default/user-data/Default/Cookies")).is_err());
    assert_eq!(share_check(Path::new("/ws/phone-pairing.txt")).unwrap().len(), 1);
    assert!(share_check(Path::new("/ws/report.pdf")).unwrap().is_empty());
    assert!(share_check(Path::new("/ws/secrets.json")).unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn serve_command_on_host_and_checks() {
    let (home, ws) = tmp("serve");
    std::fs::create_dir_all(ws.join("www")).unwrap();
    std::fs::write(ws.join("www/index.html"), "<html><title>Served</title><body><h1>dev server up</h1></body></html>").unwrap();
    let cx = Cx::local(&home, &ws);
    let r = jv(&ports::run(cx.clone(), args(json!({"action": "serve", "cmd": "exec python3 -m http.server $PORT --bind 127.0.0.1", "dir": "www"}))).await.unwrap());
    assert_eq!(r["listening"], true, "{r}");
    let port = r["port"].as_u64().unwrap();
    let c = jv(&ports::run(cx.clone(), args(json!({"action": "check", "port": port}))).await.unwrap());
    assert_eq!(c["status"], 200);
    let u = jv(&ports::run(cx.clone(), args(json!({"action": "unexpose", "port": port}))).await.unwrap());
    assert_eq!(u["stopped_server"], true);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!ports::listening(port as u16).await);
    let e = ports::run(cx.clone(), args(json!({"action": "serve", "cmd": "echo boom; exit 4"}))).await.unwrap_err();
    assert!(e.contains("boom"), "{e}");
    // deploy result carries a host-side check; site_status check fetches a path
    let d = jv(&deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "chk", "dir": "www"}))).await.unwrap());
    assert_eq!(d["check"]["status"], 200);
    assert!(d["check"]["text"].as_str().unwrap().contains("dev server up"));
    let s = jv(&deploy::status(cx, args(json!({"action": "check", "name": "chk", "path": "missing.html"}))).await.unwrap());
    assert_eq!(s["status"], 404);
}

const EXT_LAUNCH_JS: &str = r#"
const path = require('path');
let pw; for (const d of (process.env.NODE_PATH || '').split(':').filter(Boolean)) { try { pw = require(path.join(d, 'playwright')); break; } catch (_) {} }
if (!pw) pw = require('playwright');
(async () => {
  const [ext, prof, url] = process.argv.slice(-3);
  const ctx = await pw.chromium.launchPersistentContext(prof, { headless: false,
    args: ['--disable-extensions-except=' + ext, '--load-extension=' + ext, '--no-first-run'] });
  const p = ctx.pages()[0] || await ctx.newPage();
  await p.goto(url);
  console.log('READY');
  setTimeout(() => ctx.close().then(() => process.exit(0)), 90000);
})().catch((e) => { console.error(e); process.exit(1); });
"#;

/// The real MV3 extension in Chromium (headed on Xvfb) answering local_browser commands over the relay.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs a real display/GPU: headless Chromium tab capture fails with 'image readback failed'; run with --ignored on Xvfb+GPU"]
async fn real_chromium_extension_bridge() {
    let np = format!("{}/node_modules", std::env::var("HOME").unwrap_or_default());
    let ok = std::process::Command::new("node").args(["-e", "require(process.env.NODE_PATH+'/playwright')"]).env("NODE_PATH", &np).status().map(|s| s.success()).unwrap_or(false);
    if !ok || !which("Xvfb") {
        eprintln!("skip: playwright or Xvfb missing");
        return;
    }
    let (home, ws) = tmp("realext");
    std::fs::create_dir_all(ws.join("site")).unwrap();
    std::fs::write(ws.join("site/index.html"), "<title>Bridge Page</title><h1>hello bridge</h1><input id=q placeholder=Search><button onclick=\"document.querySelector('h1').textContent='clicked '+document.getElementById('q').value\">Go</button>").unwrap();
    let cx = Cx::local(&home, &ws);
    let d = jv(&deploy::run(cx.clone(), args(json!({"action": "deploy", "name": "bp", "dir": "site"}))).await.unwrap());
    let url = d["url"].as_str().unwrap().to_string();
    bridge::run(cx.clone(), args(json!({"action": "install", "dir": "ext"}))).await.unwrap();
    let disp = jv(&desktop::run(cx.clone(), args(json!({"action": "start"}))).await.unwrap())["display"].as_str().unwrap().to_string();
    let mut child = tokio::process::Command::new("node").args(["-e", EXT_LAUNCH_JS]).arg(ws.join("ext")).arg(ws.join("chrome-profile")).arg(&url)
        .env("NODE_PATH", &np).env("DISPLAY", &disp).stdout(std::process::Stdio::null()).process_group(0).kill_on_drop(true).spawn().unwrap();
    // wait for the extension's first poll
    let mut connected = false;
    for _ in 0..60 {
        let st = jv(&bridge::run(cx.clone(), args(json!({"action": "status"}))).await.unwrap());
        if st["connected"] == true {
            connected = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    assert!(connected, "extension never connected");
    let snap = jv(&bridge::run(cx.clone(), args(json!({"action": "snapshot"}))).await.unwrap());
    assert_eq!(snap["title"], "Bridge Page", "{snap}");
    let els = snap["elements"].as_array().unwrap();
    let q = els.iter().find(|e| e["tag"] == "input").unwrap()["ref"].as_str().unwrap().to_string();
    let go = els.iter().find(|e| e["tag"] == "button").unwrap()["ref"].as_str().unwrap().to_string();
    bridge::run(cx.clone(), args(json!({"action": "type", "ref": q, "text": "arc"}))).await.unwrap();
    bridge::run(cx.clone(), args(json!({"action": "click", "ref": go}))).await.unwrap();
    let snap = jv(&bridge::run(cx.clone(), args(json!({"action": "snapshot"}))).await.unwrap());
    assert!(snap["text"].as_str().unwrap().contains("clicked arc"), "{snap}");
    let tabs = bridge::run(cx.clone(), args(json!({"action": "tabs"}))).await.unwrap();
    assert!(tabs.contains("Bridge Page"));
    match bridge::run(cx.clone(), args(json!({"action": "screenshot"}))).await {
        Ok(shot) => assert!(shot.contains("[[image:"), "{shot}"),
        // some virtual displays have no GPU readback; the relay round trip is what this test is about
        Err(e) if e.contains("readback") || e.contains("screenshot unavailable") => eprintln!("note: tab capture unavailable here: {e}"),
        Err(e) => panic!("screenshot failed: {e}"),
    }
    if let Some(pid) = child.id() {
        unsafe {
            libc::kill(-(pid as i32), libc::SIGTERM);
        }
    }
    let _ = child.kill().await;
    desktop::stop(&home);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sandbox_paths_and_preview_path_checks() {
    let (home, ws) = tmp("wpath");
    std::fs::create_dir_all(ws.join("www")).unwrap();
    std::fs::write(ws.join("www/index.html"), "<h1>served ok</h1>").unwrap();
    let cx = Cx::local(&home, &ws);
    if !Path::new("/work").exists() {
        assert_eq!(cx.path("/work/www"), ws.join("www"));
        assert_eq!(cx.path("/work"), ws.clone());
    }
    let r = jv(&ports::run(cx.clone(), args(json!({"action": "serve", "cmd": "exec python3 -m http.server $PORT --bind 127.0.0.1", "dir": "/work/www"}))).await.unwrap());
    let port = r["port"].as_u64().unwrap();
    let url = r["url"].as_str().unwrap().to_string();
    for a in [json!({"action": "check", "port": port}), json!({"action": "check", "port": port, "path": format!("/p/{port}/")}),
              json!({"action": "check", "path": format!("{url}index.html")})] {
        let c = jv(&ports::run(cx.clone(), args(a.clone())).await.unwrap());
        assert_eq!(c["status"], 200, "{a} -> {c}");
        assert!(c["text"].as_str().unwrap().contains("served ok"));
    }
    ports::run(cx, args(json!({"action": "unexpose", "port": port}))).await.unwrap();
}
