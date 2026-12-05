//! Code mode (item 28): `exec` runs a JavaScript cell in a Node `vm` context with no require/process/fs; the only
//! globals are `tools.<name>(args)` (every tool the agent has, each a JSON-lines RPC back into ArcMate, so approvals
//! and caps still apply), `text()`, `image()`, timers and the standard built-ins. Only text()/image() output returns
//! to the model, which is the token lever: loops over many tool calls cost one tool result. A cell that is still
//! running after the wait returns a cell_id for `exec_wait`.

use super::runtime::rt;
use crate::tools::ToolContext;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const RUNNER: &str = r#"
const vm = require('vm');
const rl = require('readline').createInterface({ input: process.stdin });
let n = 0; const pend = new Map();
const send = (o) => process.stdout.write(JSON.stringify(o) + "\n");
const str = (v) => { if (typeof v === 'string') return v; try { return JSON.stringify(v); } catch (e) { return String(v); } };
const tools = new Proxy({}, { get: (_, name) => (args) => new Promise((res) => {
  const id = ++n; pend.set(id, (r) => { let v = r; try { v = JSON.parse(r); } catch (e) {} res(v); });
  send({ call: id, name: String(name), args: args || {} }); }) });
const sandbox = { tools, text: (v) => send({ text: str(v) }), image: (u) => send({ image: String(u) }),
  setTimeout, clearTimeout, console: { log: (...a) => send({ text: a.map(str).join(' ') }) } };
const ctx = vm.createContext(sandbox);
rl.on('line', (l) => {
  let m; try { m = JSON.parse(l); } catch (e) { return; }
  if (m.code !== undefined) {
    (async () => {
      try { await vm.runInContext('(async () => {\n' + m.code + '\n})()', ctx, { timeout: 30000 }); send({ done: true }); }
      catch (e) { send({ error: String((e && e.stack) || e).split('\n').slice(0, 6).join('\n') }); }
      setTimeout(() => process.exit(0), 50);
    })();
    return;
  }
  const p = pend.get(m.id); if (p) { pend.delete(m.id); p(m.result); }
});
"#;

#[derive(Default)]
struct Cell {
    out: Vec<String>,
    images: usize,
    done: bool,
    error: Option<String>,
    calls: usize,
    chars: usize,
}

struct Running {
    cell: Arc<Mutex<Cell>>,
    notify: Arc<tokio::sync::Notify>,
    kill: tokio::sync::mpsc::Sender<()>,
}

fn cells() -> &'static Mutex<HashMap<String, Running>> {
    static C: OnceLock<Mutex<HashMap<String, Running>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

const MAX_OUT: usize = 20_000;
const HARD_LIMIT_S: u64 = 900;

pub async fn exec(ctx: &ToolContext, code: &str, wait_s: u64) -> Result<String, String> {
    let r = rt().ok_or("no runtime")?.clone();
    let ag = r.agent_by_sid(&ctx.session_id).ok_or("exec works only inside an ArcMate agent")?;
    let tctx = ag.tool_context().ok_or("the agent's tool context is not ready")?;
    let mut child = tokio::process::Command::new("node").args(["--max-old-space-size=256", "-e", RUNNER])
        .current_dir(&ag.workdir).env_clear().env("PATH", std::env::var("PATH").unwrap_or_default())
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null())
        .kill_on_drop(true).spawn().map_err(|e| format!("node is not available: {e}"))?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    stdin.write_all(format!("{}\n", json!({"code": code})).as_bytes()).await.map_err(|e| e.to_string())?;
    let id = format!("cell_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
    let cell = Arc::new(Mutex::new(Cell::default()));
    let notify = Arc::new(tokio::sync::Notify::new());
    let (ktx, mut krx) = tokio::sync::mpsc::channel::<()>(1);
    let (wtx, mut wrx) = tokio::sync::mpsc::channel::<String>(64);
    cells().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id.clone(), Running { cell: cell.clone(), notify: notify.clone(), kill: ktx });
    // writer: tool results back to node
    tokio::spawn(async move {
        while let Some(line) = wrx.recv().await {
            if stdin.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
    });
    let (c2, n2) = (cell.clone(), notify.clone());
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        let deadline = tokio::time::sleep(std::time::Duration::from_secs(HARD_LIMIT_S));
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                _ = &mut deadline => { c2.lock().unwrap().error = Some(format!("cell stopped after {HARD_LIMIT_S}s")); break; }
                _ = krx.recv() => { c2.lock().unwrap().error = Some("cancelled".into()); break; }
                l = lines.next_line() => {
                    let Ok(Some(l)) = l else { break };
                    let Ok(m) = serde_json::from_str::<Value>(&l) else { continue };
                    if let Some(cid) = m["call"].as_i64() {
                        let name = m["name"].as_str().unwrap_or("").to_string();
                        let args = m["args"].as_object().cloned().unwrap_or_default();
                        let (t, w, c3) = (tctx.clone(), wtx.clone(), c2.clone());
                        c3.lock().unwrap().calls += 1;
                        tokio::spawn(async move {
                            let res = if name == "exec" || name == "exec_wait" { "[error] exec cannot call exec".to_string() }
                                      else { super::tools::call_any(&t, &name, args).await };
                            let _ = w.send(format!("{}\n", json!({"id": cid, "result": res}))).await;
                        });
                    } else if let Some(t) = m["text"].as_str() {
                        let mut c = c2.lock().unwrap();
                        if c.chars < MAX_OUT {
                            let t: String = t.chars().take(MAX_OUT - c.chars).collect();
                            c.chars += t.chars().count();
                            c.out.push(t);
                        }
                    } else if m["image"].is_string() {
                        c2.lock().unwrap().images += 1;
                    } else if m.get("done").is_some() {
                        break;
                    } else if let Some(e) = m["error"].as_str() {
                        c2.lock().unwrap().error = Some(e.to_string());
                        break;
                    }
                }
            }
        }
        c2.lock().unwrap().done = true;
        n2.notify_waiters();
        drop(child);
    });
    wait_cell(&id, wait_s).await
}

async fn wait_cell(id: &str, wait_s: u64) -> Result<String, String> {
    let (cell, notify) = {
        let m = cells().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let r = m.get(id).ok_or(format!("no cell {id}"))?;
        (r.cell.clone(), r.notify.clone())
    };
    let end = tokio::time::Instant::now() + std::time::Duration::from_secs(wait_s.clamp(1, 600));
    loop {
        if cell.lock().unwrap().done {
            break;
        }
        let n = notify.notified();
        if tokio::time::timeout_at(end, n).await.is_err() {
            break;
        }
    }
    let mut c = cell.lock().unwrap();
    let out = std::mem::take(&mut c.out).join("\n");
    let mut s = super::redact::redact(&out);
    if c.images > 0 {
        s += &format!("\n[{} image(s) returned]", c.images);
    }
    if let Some(e) = &c.error {
        s += &format!("\n[cell error] {e}");
    }
    if c.done {
        s += &format!("\n[cell done: {} tool call(s)]", c.calls);
        cells().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(id);
    } else {
        s += &format!("\n[cell {id} still running after {wait_s}s; exec_wait(cell_id=\"{id}\") for more]");
    }
    Ok(s.trim().to_string())
}

pub async fn wait(id: &str, terminate: bool, wait_s: u64) -> Result<String, String> {
    if terminate {
        let k = cells().lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(id).map(|r| r.kill.clone());
        if let Some(k) = k {
            let _ = k.send(()).await;
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            cells().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(id);
            return Ok(json!({"cell_id": id, "status": "cancelled"}).to_string());
        }
        return Err(format!("no cell {id}"));
    }
    wait_cell(id, wait_s).await
}
