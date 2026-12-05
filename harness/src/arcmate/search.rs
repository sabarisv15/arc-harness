//! A local SearXNG-compatible search endpoint (`/search?q=..&format=json`) so the harness's own web_search tool works
//! without a SearXNG install. Backends: Bing's RSS results, then DuckDuckGo lite. Results are titles, URLs, snippets.

use super::http;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

pub async fn start() -> Result<String, String> {
    let l = http::bind("127.0.0.1:0").await?;
    let addr = l.local_addr().map_err(|e| e.to_string())?;
    http::serve(l, Arc::new(|req| Box::pin(async move {
        let q = req.uri().query().and_then(|q| http::query_param(q, "q")).unwrap_or_default();
        if req.uri().path() != "/search" {
            return http::json(200, &json!({"ok": true}));
        }
        match search(&q).await {
            Ok(r) => http::json(200, &json!({"query": q, "results": r})),
            Err(e) => http::json(502, &json!({"error": e})),
        }
    })));
    Ok(format!("http://{addr}"))
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124 Safari/537.36")
        .build().unwrap_or_default()
}

pub async fn search(q: &str) -> Result<Vec<Value>, String> {
    if q.trim().is_empty() {
        return Ok(vec![]);
    }
    match bing(q).await {
        Ok(r) if !r.is_empty() => return Ok(r),
        _ => {}
    }
    ddg_lite(q).await
}

fn tag(item: &str, t: &str) -> String {
    let open = format!("<{t}>");
    let close = format!("</{t}>");
    item.find(&open).and_then(|i| item[i + open.len()..].find(&close).map(|j| item[i + open.len()..i + open.len() + j].to_string()))
        .map(|s| unescape(&s)).unwrap_or_default()
}

fn unescape(s: &str) -> String {
    let s = s.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>");
    html_escape::decode_html_entities(s).to_string()
}

async fn bing(q: &str) -> Result<Vec<Value>, String> {
    let url = format!("https://www.bing.com/search?format=rss&count=15&q={}", http::urlencode(q));
    let t = client().get(url).send().await.map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
    Ok(t.split("<item>").skip(1).map(|it| json!({"title": tag(it, "title"), "url": tag(it, "link"), "content": tag(it, "description"),
                                                  "engine": "bing"}))
        .filter(|v| v["url"].as_str().is_some_and(|u| u.starts_with("http"))).collect())
}

async fn ddg_lite(q: &str) -> Result<Vec<Value>, String> {
    let url = format!("https://lite.duckduckgo.com/lite/?q={}", http::urlencode(q));
    let t = client().get(url).send().await.map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
    let mut out = vec![];
    for chunk in t.split("class=\"result-link\"").skip(1) {
        let href = chunk.split("href=\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("");
        let title = chunk.split('>').nth(1).and_then(|x| x.split('<').next()).unwrap_or("");
        let snip = chunk.split("result-snippet").nth(1).and_then(|x| x.split('>').nth(1)).and_then(|x| x.split("</td").next()).unwrap_or("");
        let strip = regex::Regex::new("<[^>]+>").unwrap();
        out.push(json!({"title": unescape(title), "url": unescape(href), "content": unescape(&strip.replace_all(snip, "")), "engine": "duckduckgo"}));
    }
    if out.is_empty() {
        return Err("no search backend answered (bing rss, duckduckgo lite)".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn rss_tag() {
        let it = "<title>A &amp; B</title><link>https://x.y/</link><description><![CDATA[snip]]></description>";
        assert_eq!(super::tag(it, "title"), "A & B");
        assert_eq!(super::tag(it, "description"), "snip");
    }
}
