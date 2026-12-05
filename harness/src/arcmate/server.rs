//! `arc-harness arcmate serve`: the ArcMate HTTP API. Sessions, messages (with attachments), the user channel as
//! JSON or SSE, confirmations and questions, interrupts, files, secure credential entry, webhooks for event
//! automations, published sites, usage / diagnostics / trace / health. Bearer auth when `server.token_env` is set.

use super::http::{self, Body};
use super::runtime::Runtime;
use super::store::now;
use base64::Engine;
use hyper::{Method, Request, Response};
use serde_json::{json, Value};
use std::sync::Arc;

pub async fn serve(r: Arc<Runtime>) -> Result<String, String> {
    let addr = format!("{}:{}", r.cfg.server.host, r.cfg.server.port);
    let l = http::bind(&addr).await?;
    let token = std::env::var(&r.cfg.server.token_env).unwrap_or_default();
    let rr = r.clone();
    http::serve(l, Arc::new(move |req| {
        let r = rr.clone();
        let token = token.clone();
        Box::pin(async move {
            let path = req.uri().path().to_string();
            let open = path == "/health" || path.starts_with("/sites/") || path == "/" || super::ext::is_public(&path);
            if !token.is_empty() && !open {
                let ok = req.headers().get("authorization").and_then(|v| v.to_str().ok()).map(|v| v.trim_start_matches("Bearer ").trim() == token)
                    .unwrap_or(false) || req.uri().query().and_then(|q| http::query_param(q, "token")).is_some_and(|t| t == token);
                if !ok {
                    return http::json(401, &json!({"error": "missing or wrong bearer token"}));
                }
            }
            match route(r.clone(), req).await {
                Ok(resp) => resp,
                Err((code, m)) => http::json(code, &json!({"error": m})),
            }
        })
    }));
    Ok(addr)
}

type R = Result<Response<Body>, (u16, String)>;

fn bad(m: impl Into<String>) -> (u16, String) {
    (400, m.into())
}

async fn body_json(req: Request<hyper::body::Incoming>) -> Result<Value, (u16, String)> {
    let (_, b) = http::body_bytes(req, 64 << 20).await.map_err(bad)?;
    if b.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(&b).map_err(|e| bad(format!("JSON body: {e}")))
}

async fn route(r: Arc<Runtime>, req: Request<hyper::body::Incoming>) -> R {
    let m = req.method().clone();
    let path = req.uri().path().to_string();
    let q = req.uri().query().unwrap_or("").to_string();
    let seg: Vec<String> = path.trim_matches('/').split('/').map(http::urldecode).collect();
    let seg: Vec<&str> = seg.iter().map(|s| s.as_str()).collect();
    match (&m, seg.as_slice()) {
        (&Method::GET, [""]) => Ok(http::text(200, "text/html", INDEX)),
        (&Method::GET, ["health"]) => Ok(http::json(200, &json!({"status": "ok", "service": "arcmate", "uptime_s": now() - r.started,
            "live_sessions": r.live_sessions().len(), "hygiene": super::hygiene::snapshot(), "outbox": super::durable::stats(&r.store), "resilience": super::gateway::status(), "machine": super::guard::status(&r), "models": r.cfg.models.iter().map(|m| &m.id).collect::<Vec<_>>(),
            "spend": r.cfg.models.iter().map(|m| json!({"model": m.id, "usd": super::gateway::spent(&m.id), "cap": m.spend_cap_usd})).collect::<Vec<_>>()}))),
        (&Method::GET, ["v1", "sessions"]) => Ok(http::json(200, &json!(r.store.sessions(200)))),
        (&Method::POST, ["v1", "sessions"]) => {
            let b = body_json(req).await?;
            let id = b["id"].as_str().map(String::from).unwrap_or_else(|| format!("s{}", &uuid::Uuid::new_v4().simple().to_string()[..10]));
            r.open_session(&id, b["model"].as_str(), b["project"].as_str().unwrap_or("")).map_err(bad)?;
            Ok(http::json(201, &json!({"id": id})))
        }
        (&Method::GET, ["v1", "sessions", sid]) => {
            let s = r.store.session(sid).ok_or((404, "no such session".into()))?;
            let agents: Vec<Value> = r.session_agents(sid).iter().map(|a| a.summary()).collect();
            Ok(http::json(200, &json!({"session": s, "agents": agents, "plan": r.store.plan(sid, "/root"),
                                       "pending_approvals": r.gate.pending_for(sid), "usage": r.store.usage_totals(sid, 0.0)})))
        }
        (&Method::DELETE, ["v1", "sessions", sid]) => {
            for a in r.session_agents(sid) {
                let _ = r.interrupt(sid, &a.path, true);
            }
            r.store.delete_session(sid);
            Ok(http::json(200, &json!({"deleted": sid})))
        }
        (&Method::POST, ["v1", "sessions", sid, "messages"]) => {
            let sid = sid.to_string();
            let b = body_json(req).await?;
            let text = b["text"].as_str().or(b["content"].as_str()).unwrap_or("").to_string();
            let files = save_attachments(&r, &sid, &b["attachments"]).map_err(bad)?;
            if text.trim().is_empty() && files.is_empty() {
                return Err(bad("text is empty"));
            }
            let before = r.store.messages(&sid, 0).last().and_then(|m| m["id"].as_i64()).unwrap_or(0);
            let id = r.user_message(&sid, &text, &files).map_err(bad)?;
            if b["wait"].as_bool().unwrap_or(false) {
                let t = b["timeout_s"].as_f64().unwrap_or(600.0);
                let end = now() + t;
                // wait for the turn to start, then until the whole session is quiet
                tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                while now() < end && !r.session_quiet(&sid) {
                    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                }
                let replies: Vec<Value> = r.store.messages(&sid, before).into_iter().filter(|m| m["role"] == "assistant").collect();
                return Ok(http::json(200, &json!({"message_id": id, "replies": replies, "done": r.session_quiet(&sid)})));
            }
            Ok(http::json(202, &json!({"message_id": id})))
        }
        (&Method::GET, ["v1", "sessions", sid, "messages"]) => {
            let after = http::query_param(&q, "after").and_then(|x| x.parse().ok()).unwrap_or(0);
            Ok(http::json(200, &json!(r.store.messages(sid, after))))
        }
        (&Method::GET, ["v1", "sessions", sid, "events"]) => {
            let mut sub = crate::events::bus().subscribe(sid, true, 0, None);
            let (tx, rx) = tokio::sync::mpsc::channel(64);
            tokio::spawn(async move {
                while let Some(ev) = sub.next().await {
                    let t = ev["type"].as_str().unwrap_or("");
                    // the user-facing stream: channel messages, plans, agent lifecycle, approvals; not internal deltas
                    if !(t.starts_with("arcmate_") || t.starts_with("approval_")) {
                        continue;
                    }
                    if tx.send(format!("event: {t}\ndata: {}\n\n", ev)).await.is_err() {
                        break;
                    }
                }
            });
            Ok(http::sse(rx))
        }
        (&Method::POST, ["v1", "sessions", sid, "interrupt"]) => {
            let b = body_json(req).await?;
            let agent = b["agent"].as_str().unwrap_or("/root");
            Ok(http::json(200, &json!({"result": r.interrupt(sid, agent, b["close"].as_bool().unwrap_or(false)).map_err(bad)?})))
        }
        (&Method::GET, ["v1", "sessions", sid, "trace"]) => Ok(http::json(200, &trace(&r, sid))),
        (&Method::GET, ["v1", "sessions", sid, "approvals"]) => {
            let ids = r.gate.pending_for(sid);
            Ok(http::json(200, &json!({"pending": ids.iter().map(|i| json!({"request_id": i, "kind": r.gate.kind_of(i)})).collect::<Vec<_>>()})))
        }
        (&Method::POST, ["v1", "approvals", rid]) => {
            let rid = rid.to_string();
            let b = body_json(req).await?;
            let v = b.get("value").cloned().or(b.get("approved").cloned()).or(b.get("answers").map(|a| json!({"answers": a})))
                .unwrap_or(json!(false));
            Ok(http::json(200, &json!({"resolved": r.gate.resolve(&rid, v, None)})))
        }
        (&Method::GET, ["v1", "files", id]) => {
            let a = r.store.artifact(id.parse().map_err(|_| bad("id"))?).ok_or((404, "no such file".into()))?;
            let bytes = std::fs::read(a["path"].as_str().unwrap_or("")).map_err(|e| (404, e.to_string()))?;
            Ok(Response::builder().status(200).header("content-type", a["mime"].as_str().unwrap_or("application/octet-stream"))
                .header("content-disposition", format!("inline; filename=\"{}\"", a["name"].as_str().unwrap_or("file")))
                .body(http::full(bytes)).unwrap())
        }
        (&Method::GET, ["v1", "sessions", sid, "artifacts"]) => Ok(http::json(200, &json!(r.store.artifacts(sid)))),
        (&Method::POST, ["v1", "credentials", name]) => {
            let name = name.to_string();
            let b = body_json(req).await?;
            let v = b["value"].as_str().ok_or(bad("value"))?;
            super::creds::save(&r, &name, v, b["description"].as_str().unwrap_or(""), b["env"].as_str().unwrap_or(""),
                               b["hosts"].as_str().unwrap_or("")).map_err(bad)?;
            if let Some(sid) = b["session"].as_str() {
                let _ = r.deliver(sid, "/root", "system", "high", "event", &format!("The user saved the credential {name}; continue."));
            }
            Ok(http::json(200, &json!({"saved": name})))
        }
        (&Method::GET, ["v1", "credentials"]) => Ok(http::json(200, &json!(r.store.credentials()))),
        (&Method::POST, ["v1", "events", rest @ ..]) => {
            let name = rest.join("/");
            let (_, b) = http::body_bytes(req, 1 << 20).await.map_err(bad)?;
            let n = super::scheduler::fire_event(&r, &name, &String::from_utf8_lossy(&b));
            Ok(http::json(200, &json!({"event": name, "fired": n})))
        }
        (&Method::GET, ["v1", "automations"]) => Ok(http::json(200, &json!(r.store.automations(None)))),
        (&Method::GET, ["v1", "usage"]) => Ok(http::json(200, &json!({"by_model": r.store.usage_summary(None)["by_model"],
                                                                       "totals": r.store.usage_totals("", 0.0)}))),
        (&Method::GET, ["v1", "diagnostics"]) => Ok(http::json(200, &json!(r.store.diagnostics(200)))),
        (&Method::GET, ["v1", "memories"]) => Ok(http::json(200, &json!({"memories": r.store.memories(&[], 500), "wiki": r.store.wiki_index(500)}))),
        (&Method::DELETE, ["v1", "memories", id]) => Ok(http::json(200, &json!({"deleted": r.store.delete_memory(id.parse().map_err(|_| bad("id"))?)}))),
        (&Method::POST, ["v1", "feedback"]) => {
            let b = body_json(req).await?;
            r.store.diag(b["session"].as_str().unwrap_or(""), "feedback", &b.to_string());
            Ok(http::json(200, &json!({"thanks": true})))
        }
        (&Method::GET, ["sites", name, rest @ ..]) => {
            let base = r.cfg.home().join("sites").join(super::memory::slug(name));
            let rel = if rest.is_empty() || rest.join("/").is_empty() { "index.html".to_string() } else { rest.join("/") };
            if rel.contains("..") {
                return Err(bad("path"));
            }
            let p = base.join(&rel);
            let bytes = std::fs::read(&p).map_err(|_| (404, "not found".into()))?;
            let mime = super::extras::validate_file(&p).map(|v| v.0).unwrap_or("application/octet-stream".into());
            Ok(http::text(200, &mime, bytes))
        }
        _ => {
            let segments: Vec<String> = seg.iter().map(|x| x.to_string()).collect();
            let headers: Vec<(String, String)> = req.headers().iter()
                .map(|(k, v)| (k.as_str().to_ascii_lowercase(), v.to_str().unwrap_or("").to_string())).collect();
            let (_, body) = http::body_bytes(req, 32 << 20).await.map_err(bad)?;
            let er = super::ext::ExtRequest { method: m.to_string(), segments, query: q.clone(), headers, body: body.to_vec() };
            match super::ext::route(r.clone(), &er).await {
                Some(super::ext::ExtResponse::Json(c, v)) => Ok(http::json(c, &v)),
                Some(super::ext::ExtResponse::Bytes(c, ct, b)) => Ok(http::text(c, &ct, b)),
                None => Err((404, format!("no route {m} {path}"))),
            }
        }
    }
}

fn save_attachments(r: &Runtime, sid: &str, a: &Value) -> Result<Vec<Value>, String> {
    let mut out = vec![];
    let dir = r.session_workdir(sid).join("attachments");
    let _ = std::fs::create_dir_all(&dir);
    for f in a.as_array().cloned().unwrap_or_default() {
        let name = super::memory::slug(f["name"].as_str().unwrap_or("file")).replace("-txt", ".txt");
        let raw = f["name"].as_str().unwrap_or("file");
        let fname = std::path::Path::new(raw).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or(name);
        let bytes = if let Some(b) = f["content_base64"].as_str() {
            base64::engine::general_purpose::STANDARD.decode(b).map_err(|e| format!("{fname}: {e}"))?
        } else {
            f["text"].as_str().unwrap_or("").as_bytes().to_vec()
        };
        let p = dir.join(&fname);
        std::fs::write(&p, &bytes).map_err(|e| e.to_string())?;
        let v = super::extras::validate_file(&p)?;
        out.push(json!({"name": fname, "path": format!("attachments/{fname}"), "mime": v.0, "size": bytes.len()}));
    }
    Ok(out)
}

/// The full searchable trace of a session (item 84): channel, mail, plans, usage, diagnostics.
pub fn trace(r: &Runtime, sid: &str) -> Value {
    let mail = r.store.q("SELECT id,to_path,from_path,priority,kind,text,ts,delivered FROM mail WHERE session=? ORDER BY id", &[sid.into()])
        .unwrap_or_default();
    let mail: Vec<Value> = mail.iter().map(|row| json!(row.iter().map(super::store::val_json).collect::<Vec<_>>())).collect();
    json!({"session": r.store.session(sid), "messages": r.store.messages(sid, 0), "mail": mail, "agents": r.store.agents(sid),
           "plan": r.store.plan(sid, "/root"), "usage": r.store.usage_totals(sid, 0.0),
           "diagnostics": r.store.diagnostics(500).into_iter().filter(|d| d["session"] == sid).collect::<Vec<_>>()})
}

const INDEX: &str = r#"<!doctype html><meta charset=utf-8><title>ArcMate</title>
<style>body{font:15px system-ui;max-width:760px;margin:2em auto;padding:0 1em}#log div{margin:.4em 0;padding:.5em;border-radius:6px;background:#f3f4f6}
#log .user{background:#dbeafe}input{width:80%;padding:.5em}</style>
<h2>ArcMate</h2><p>session <input id=s value=web style="width:10em"></p><div id=log></div>
<form id=f><input id=t placeholder="Message ArcMate"><button>Send</button></form>
<script>
let es,last=0;const tok=new URLSearchParams(location.search).get('token')||'';const H={'content-type':'application/json',...(tok?{authorization:'Bearer '+tok}:{})};
function add(c,t){const d=document.createElement('div');d.className=c;d.textContent=t;log.appendChild(d)}
async function poll(){const r=await fetch(`/v1/sessions/${s.value}/messages?after=${last}`,{headers:H});if(r.ok){for(const m of await r.json()){last=m.id;add(m.role,(m.kind!=='final'&&m.role!=='user'?'['+m.kind+'] ':'')+m.text)}}setTimeout(poll,1500)}
f.onsubmit=async e=>{e.preventDefault();await fetch('/v1/sessions',{method:'POST',headers:H,body:JSON.stringify({id:s.value})});
await fetch(`/v1/sessions/${s.value}/messages`,{method:'POST',headers:H,body:JSON.stringify({text:t.value})});t.value=''};poll();
</script>"#;
