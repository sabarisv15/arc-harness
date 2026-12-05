//! ArcMate area `platform` (inventory items 17, 23, 24, 26, 40-47, 53, 54, 56, 61, 66, 70-73, 78, 79, 87, 88, 90).
//! Tools are deferred (reached through use_tool / exec); hooks plug into the core via `super::ext`.
//! Config: `extensions: {platform: {tz, location, profile:{..}, rbac:{..}, mail_rules:{..}, routing:{..}, git:{trailer}}}`.

pub mod artifacts;
pub mod citations;
pub mod content;
pub mod followthrough;
pub mod gitflow;
pub mod health;
pub mod jobs;
pub mod mail;
pub mod nudges;
pub mod parity;
pub mod policy;
pub mod privacy;
pub mod rbac;
pub mod spawn;
pub mod timectx;
pub mod util;
pub mod webx;
pub mod workspace;
#[cfg(test)]
mod e2e;

use super::ext::{ExtCall, ExtRequest, ExtResponse, ExtTool, Extension, BoxFut};
use super::runtime::{Agent, Runtime};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Area;

fn s(c: &ExtCall, k: &str) -> String {
    c.args.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn strs(c: &ExtCall, k: &str) -> Vec<String> {
    match c.args.get(k) {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).filter(|x| !x.trim().is_empty()).collect(),
        Some(Value::String(x)) if !x.trim().is_empty() => vec![x.clone()],
        _ => vec![],
    }
}

fn num(c: &ExtCall, k: &str, d: f64) -> f64 {
    c.args.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|x| x.parse().ok()))).unwrap_or(d)
}

fn flag(c: &ExtCall, k: &str, d: bool) -> bool {
    c.args.get(k).and_then(|v| v.as_bool().or_else(|| v.as_str().map(|x| x == "true"))).unwrap_or(d)
}

fn home(r: &Runtime) -> PathBuf {
    r.cfg.home()
}

fn pcfg(r: &Runtime) -> Value {
    r.cfg.ext_config("platform")
}

fn resolve(c: &ExtCall, p: &str) -> Result<PathBuf, String> {
    super::tools::resolve_in(&c.workdir, p).ok_or_else(|| format!("[error] no such file: {p} (paths are relative to {})", c.workdir))
}

/// The jobs owner key for an agent (jobs are private to the agent that started them).
fn owner(a: &Agent) -> String {
    format!("{}{}", a.session, a.path)
}

fn session_user(r: &Runtime, session: &str) -> String {
    r.store.kv_get(&format!("platform.session_user.{session}")).filter(|u| !u.is_empty()).unwrap_or_else(|| "owner".into())
}

/// URLs this session has seen in tool results (search hits, fetched pages): the citation allowlist.
/// Tool names a user-facing reply must not mention (extension tools plus the core ones with underscores).
fn tool_names() -> Vec<String> {
    super::ext::tools().iter().map(|t| t.name.clone()).chain(["web_search", "web_fetch", "send_message", "share_file", "spawn_agent",
        "message_agent", "use_tool", "tool_catalog", "update_plan"].map(String::from)).collect()
}

/// The latest user message per session (from turn_context), for the reply review.
fn last_user_text() -> &'static std::sync::Mutex<std::collections::HashMap<String, String>> {
    static U: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, String>>> = std::sync::OnceLock::new();
    U.get_or_init(Default::default)
}

fn known_urls(r: &Runtime, session: &str) -> BTreeSet<String> {
    let mut k = BTreeSet::new();
    for t in r.store.traces(session, "") {
        k.extend(citations::urls_in(&t.to_string()));
    }
    if let Some(v) = r.store.kv_get(&format!("platform.seen_urls.{session}")) {
        k.extend(v.lines().map(citations::norm_url));
    }
    k
}

fn remember_urls(r: &Runtime, session: &str, urls: &[String]) {
    let key = format!("platform.seen_urls.{session}");
    let mut cur: Vec<String> = r.store.kv_get(&key).unwrap_or_default().lines().map(String::from).collect();
    cur.extend(urls.iter().cloned());
    cur.sort();
    cur.dedup();
    let n = cur.len();
    if n > 2000 {
        cur.drain(..n - 2000);
    }
    r.store.kv_set(&key, &cur.join("\n"));
}

fn ok_json(v: Value) -> Result<String, String> {
    Ok(v.to_string())
}

// ------------------------------------------------------------------ tools

fn t_assets() -> Vec<ExtTool> {
    vec![
        ExtTool::new("asset_save", "files assets library", "Save a workspace file into the versioned asset library (validated; same name = new version). Returns its arcmate://assets URL.",
            json!({"type":"object","properties":{"path":{"type":"string"},"name":{"type":"string","description":"asset name; default = file name"},"note":{"type":"string"}},"required":["path"]}),
            |c: ExtCall| async move {
                let src = resolve(&c, &s(&c, "path"))?;
                let lib = artifacts::Library::open(&home(&c.runtime));
                let (a, v, w) = lib.save(&src, &s(&c, "name"), &s(&c, "note"), &c.agent.session).map_err(|e| format!("[error] not saved: {}", e.join("; ")))?;
                let size = std::fs::metadata(&src).map(|m| m.len() as i64).unwrap_or(0);
                c.runtime.store.add_artifact(&c.agent.session, &a.name, &lib.dir.join(&a.latest().file).display().to_string(), &a.subtype, size, &a.preview);
                Ok(format!("{}{}", artifacts::asset_line(&a, v), if w.is_empty() { String::new() } else { format!("\nwarnings: {}", w.join("; ")) }))
            }),
        ExtTool::new("asset_search", "files assets library", "Search the asset library (all sessions) by name, note or preview text; media = image|document|spreadsheet|slides|audio|video|code|data|archive.",
            json!({"type":"object","properties":{"query":{"type":"string"},"media":{"type":"string"},"limit":{"type":"integer"}}}),
            |c: ExtCall| async move {
                let lib = artifacts::Library::open(&home(&c.runtime));
                let hits = lib.search(&s(&c, "query"), &s(&c, "media"), num(&c, "limit", 10.0) as usize);
                if hits.is_empty() {
                    return Ok("no assets match".into());
                }
                Ok(hits.iter().map(|a| artifacts::asset_line(a, a.latest().v)).collect::<Vec<_>>().join("\n"))
            }),
        ExtTool::new("asset_get", "files assets library", "Copy an asset (arcmate://assets/<slug>[/vN] or its name) into the workspace so you can read or edit it.",
            json!({"type":"object","properties":{"ref":{"type":"string"},"to":{"type":"string","description":"destination path; default = asset file name"}},"required":["ref"]}),
            |c: ExtCall| async move {
                let lib = artifacts::Library::open(&home(&c.runtime));
                let (a, p) = lib.resolve(&s(&c, "ref")).ok_or("[error] no such asset; try asset_search")?;
                let to = if s(&c, "to").is_empty() { a.name.clone() } else { s(&c, "to") };
                let dst = Path::new(&c.workdir).join(&to);
                if !dst.starts_with(&c.workdir) {
                    return Err("[error] destination must be inside the workspace".into());
                }
                if let Some(d) = dst.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                std::fs::copy(&p, &dst).map_err(|e| format!("[error] copy: {e}"))?;
                Ok(format!("copied {} to {to}", a.url(None)))
            }),
        ExtTool::new("validate_files", "files validate check", "Check files before sharing: real format (magic bytes), not empty, not truncated, no placeholder text, parseable JSON/CSV/HTML. Returns ok or problems per file.",
            json!({"type":"object","properties":{"paths":{"type":"array","items":{"type":"string"}}},"required":["paths"]}),
            |c: ExtCall| async move {
                let mut out = vec![];
                for p in strs(&c, "paths") {
                    let line = match resolve(&c, &p) {
                        Err(e) => format!("{p}: {e}"),
                        Ok(hp) => match artifacts::validate(&hp) {
                            Ok(v) => format!("{p}: ok ({} {}){}", v.media, v.subtype, if v.warnings.is_empty() { String::new() } else { format!("; warnings: {}", v.warnings.join("; ")) }),
                            Err(e) => format!("{p}: PROBLEM {}", e.join("; ")),
                        },
                    };
                    out.push(line);
                }
                if out.is_empty() { Err("[error] give paths".into()) } else { Ok(out.join("\n")) }
            }),
        ExtTool::new("send_files", "files deliver message attachments", "Deliver one message with several attachments to the user (all validated first; versioned in the library). final=true marks it as the turn's final answer.",
            json!({"type":"object","properties":{"message":{"type":"string"},"paths":{"type":"array","items":{"type":"string"}},"final":{"type":"boolean"}},"required":["message","paths"]}),
            |c: ExtCall| async move {
                let r = c.runtime.clone();
                let mut files = vec![];
                for p in strs(&c, "paths") {
                    files.push((p.clone(), resolve(&c, &p)?));
                }
                let m = artifacts::deliver(&home(&r), &c.agent.session, &s(&c, "message"), &files, flag(&c, "final", false))?;
                let mut posted = vec![];
                for a in m["attachments"].as_array().cloned().unwrap_or_default() {
                    let hp = a["host_path"].as_str().unwrap_or("").to_string();
                    let name = Path::new(a["path"].as_str().unwrap_or("")).file_name().unwrap_or_default().to_string_lossy().to_string();
                    let size = std::fs::metadata(&hp).map(|m| m.len() as i64).unwrap_or(0);
                    let id = r.store.add_artifact(&c.agent.session, &name, &hp, a["subtype"].as_str().unwrap_or(""), size, a["preview"].as_str().unwrap_or(""));
                    posted.push(json!({"artifact_id": id, "name": name, "path": hp, "url": format!("/v1/files/{id}"), "asset": a["url"], "warnings": a["warnings"]}));
                }
                let kind = if flag(&c, "final", false) { "final" } else { "file" };
                r.post(&c.agent.session, kind, &s(&c, "message"), &posted);
                if kind == "final" {
                    c.agent.sent_final.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                Ok(format!("sent {} attachment(s)", posted.len()))
            }),
    ]
}

fn t_quality() -> Vec<ExtTool> {
    vec![
        ExtTool::new("check_citations", "citations quality answer lint", "Lint a draft answer: cited URLs must come from this session's tool results, anchors must be descriptive, no reference-list section, no bare URLs.",
            json!({"type":"object","properties":{"answer":{"type":"string"}},"required":["answer"]}),
            |c: ExtCall| async move {
                let known = known_urls(&c.runtime, &c.agent.session);
                Ok(citations::render(&citations::lint(&s(&c, "answer"), &known)))
            }),
        ExtTool::new("check_reply", "quality policy lint reply", "Lint a draft user-facing reply against the behaviour rules (tool names, filler, credit estimates, emojis, italics) and the citation rules.",
            json!({"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}),
            |c: ExtCall| async move {
                let names = tool_names();
                let refs: Vec<&str> = names.iter().map(|x| x.as_str()).collect();
                let text = s(&c, "text");
                let mut lines: Vec<String> = policy::lint_reply(&text, &refs, false).iter().map(|v| format!("rule {}: {}", v.rule, v.detail)).collect();
                let cit = citations::lint(&text, &known_urls(&c.runtime, &c.agent.session));
                if !cit.is_empty() {
                    lines.push(citations::render(&cit));
                }
                Ok(if lines.is_empty() { "ok: no problems found".into() } else { lines.join("\n") })
            }),
    ]
}

fn t_git() -> Vec<ExtTool> {
    vec![
        ExtTool::new("git_commit", "git commit code", "Commit in a repo with the required co-author trailer added exactly once. paths empty = all changes.",
            json!({"type":"object","properties":{"message":{"type":"string"},"paths":{"type":"array","items":{"type":"string"}},"dir":{"type":"string","description":"repo dir relative to the workspace"}},"required":["message"]}),
            |c: ExtCall| async move {
                let dir = if s(&c, "dir").is_empty() { c.workdir.clone() } else { resolve(&c, &s(&c, "dir"))?.display().to_string() };
                let trailer = pcfg(&c.runtime)["git"]["trailer"].as_str().unwrap_or(gitflow::DEFAULT_TRAILER).to_string();
                gitflow::commit(&dir, &s(&c, "message"), &strs(&c, "paths"), &trailer).await
            }),
        ExtTool::new("pr_status", "git pr github review ci", "State of a pull request (URL, number or branch): open/merged, review decision, CI checks, failing checks, comments.",
            json!({"type":"object","properties":{"pr":{"type":"string"},"dir":{"type":"string"}},"required":["pr"]}),
            |c: ExtCall| async move {
                let dir = if s(&c, "dir").is_empty() { c.workdir.clone() } else { resolve(&c, &s(&c, "dir"))?.display().to_string() };
                Ok(gitflow::gh_state(&dir, &s(&c, "pr")).await?.summary())
            }),
        ExtTool::new("pr_watch", "git pr watch review ci automation", "Watch a PR: you get mail when CI finishes or fails, a review or comment arrives, or it merges/closes. Created automatically after a PR is opened.",
            json!({"type":"object","properties":{"pr":{"type":"string"},"dir":{"type":"string"},"interval_s":{"type":"number"}},"required":["pr"]}),
            |c: ExtCall| async move {
                let dir = if s(&c, "dir").is_empty() { c.workdir.clone() } else { resolve(&c, &s(&c, "dir"))?.display().to_string() };
                let id = gitflow::add_watch(&c.runtime.store, &c.agent.session, &c.agent.path, "pr", &s(&c, "pr"), &dir, num(&c, "interval_s", 120.0))?;
                Ok(format!("watching {} as {id}; news arrives as mail", s(&c, "pr")))
            }),
        ExtTool::new("watch_list", "watch pr automation", "List this session's active watches (PRs, deployed URLs).", json!({"type":"object","properties":{}}),
            |c: ExtCall| async move {
                let w = gitflow::watches(&c.runtime.store, &c.agent.session);
                Ok(if w.is_empty() { "no active watches".into() } else { w.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\n") })
            }),
        ExtTool::new("watch_stop", "watch pr automation", "Stop a watch by id.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}),
            |c: ExtCall| async move { Ok(if gitflow::stop_watch(&c.runtime.store, &s(&c, "id")) { "stopped".into() } else { "no such watch".into() }) }),
    ]
}

fn t_jobs() -> Vec<ExtTool> {
    vec![
        ExtTool::new("job_start", "jobs background interactive stdin process", "Start a long-running or interactive command in the background (pseudo-terminal). Returns a job id and first output; continue with job_io.",
            json!({"type":"object","properties":{"command":{"type":"string"},"yield_ms":{"type":"integer"}},"required":["command"]}),
            |c: ExtCall| async move {
                let cmd = s(&c, "command");
                if let Some(w) = policy::busy_wait(&cmd) {
                    if cmd.trim_start().starts_with("sleep") {
                        return Err(format!("[error] {w}"));
                    }
                }
                let env = workspace::install_env(Path::new(&c.workdir));
                let j = jobs::start(&owner(&c.agent), &cmd, &c.workdir, &env)?;
                Ok(jobs::io(&j, "", num(&c, "yield_ms", 3000.0) as u64).await)
            }),
        ExtTool::new("job_io", "jobs background interactive stdin process", "Send input to a job and read new output. chars: text to type (\\x03 = Ctrl-C, \\x04 = Ctrl-D); Enter is added unless enter=false or chars ends with \\n. Empty chars = just read. Waits up to yield_ms.",
            json!({"type":"object","properties":{"id":{"type":"string"},"chars":{"type":"string"},"enter":{"type":"boolean"},"yield_ms":{"type":"integer"}},"required":["id"]}),
            |c: ExtCall| async move {
                let j = jobs::get_owned(&owner(&c.agent), &s(&c, "id")).ok_or("[error] no such job (see job_list)")?;
                let chars = jobs::with_enter(&s(&c, "chars"), flag(&c, "enter", true));
                Ok(jobs::io(&j, &chars, num(&c, "yield_ms", 3000.0) as u64).await)
            }),
        ExtTool::new("job_list", "jobs background process", "List your background jobs.", json!({"type":"object","properties":{}}),
            |c: ExtCall| async move {
                let l = jobs::list(&owner(&c.agent));
                Ok(if l.is_empty() { "no jobs".into() } else {
                    l.iter().map(|j| format!("{} [{}] {}s {}", j.id, jobs::lock(&j.exit).map(|e| format!("exited {e}")).unwrap_or("running".into()),
                                             j.started.elapsed().as_secs(), util::preview(&j.cmd, 80))).collect::<Vec<_>>().join("\n")
                })
            }),
        ExtTool::new("job_kill", "jobs background process", "Kill a background job.", json!({"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}),
            |c: ExtCall| async move {
                let j = jobs::get_owned(&owner(&c.agent), &s(&c, "id")).ok_or("[error] no such job")?;
                jobs::kill(&j);
                Ok(format!("killed {}", j.id))
            }),
    ]
}

async fn search_tool(c: ExtCall) -> Result<String, String> {
    let mut qs = vec![s(&c, "query")];
    qs.extend(strs(&c, "reformulations").into_iter().take(2));
    qs.retain(|q| !q.trim().is_empty());
    if qs.is_empty() {
        return Err("[error] give a query".into());
    }
    let (inc, exc) = (strs(&c, "domains"), strs(&c, "excluded_domains"));
    let mut set = tokio::task::JoinSet::new();
    for (i, q) in qs.iter().enumerate() {
        // domain filters go to the backend too (site:) when there is exactly one include domain
        let q2 = if inc.len() == 1 { format!("{q} site:{}", webx::norm_domain(&inc[0])) } else { q.clone() };
        set.spawn(async move { (i, super::search::search(&q2).await.unwrap_or_default()) });
    }
    let mut lists: Vec<Vec<Value>> = vec![vec![]; qs.len()];
    while let Some(Ok((i, l))) = set.join_next().await {
        lists[i] = l;
    }
    let rows = webx::merge(&lists, &inc, &exc, num(&c, "limit", 10.0) as usize);
    let urls: Vec<String> = rows.iter().filter_map(|r| r["url"].as_str().map(String::from)).collect();
    remember_urls(&c.runtime, &c.agent.session, &urls);
    if let Some(ctx) = c.agent.tool_context() {
        let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        st.web_search_hosts.extend(urls.iter().map(|u| webx::host_of(u)));
    }
    Ok(webx::render_results(&qs, &rows))
}

async fn fetch_tool(c: ExtCall) -> Result<String, String> {
    let url = s(&c, "url");
    webx::ssrf_check(&url).await?;
    let f = webx::fetch(&home(&c.runtime), &url, flag(&c, "cache_enabled", true)).await?;
    remember_urls(&c.runtime, &c.agent.session, &[url.clone(), f.final_url.clone()]);
    let md = webx::to_markdown(&f);
    let prompt = s(&c, "prompt");
    let max = num(&c, "max_length", 12000.0) as usize;
    if prompt.is_empty() {
        return Ok(webx::cap(&md, max));
    }
    let (slice, _) = crate::tools::web::select_relevant_slice(&md, &prompt, 24_000);
    let r = &c.runtime;
    let settings = r.settings_tagged(Some(&c.agent.model), &c.agent.orch_sid);
    let msgs = vec![json!({"role":"system","content": webx::EXTRACT_SYSTEM}),
                    json!({"role":"user","content": format!("Request: {prompt}\nURL: {}\n\n<page>\n{slice}\n</page>", f.final_url)})];
    let o = crate::llm::RequestOpts { enable_thinking: Some(false), max_tokens: Some(1500), ..Default::default() };
    match crate::llm::LlmClient::new(settings).chat(&msgs, &o).await {
        Ok(res) if !res.content.trim().is_empty() => Ok(format!("[extracted from {}]\n{}", f.final_url, res.content.trim())),
        _ => Ok(format!("[extraction unavailable; relevant part of {}]\n{}", f.final_url, webx::cap(&slice, max))),
    }
}

fn t_web() -> Vec<ExtTool> {
    vec![
        ExtTool::new("search_web", "web search research domains", "Web search with up to 2 reformulations merged into one deduplicated list, plus domain include/exclude filters.",
            json!({"type":"object","properties":{"query":{"type":"string"},"reformulations":{"type":"array","items":{"type":"string"},"maxItems":2},
                   "domains":{"type":"array","items":{"type":"string"}},"excluded_domains":{"type":"array","items":{"type":"string"}},"limit":{"type":"integer"}},"required":["query"]}),
            |c: ExtCall| search_tool(c)),
        ExtTool::new("fetch_url", "web fetch page extract read", "Fetch a public URL as clean markdown (15-min cache; cache_enabled=false for fresh). With prompt, returns only the extracted answer.",
            json!({"type":"object","properties":{"url":{"type":"string"},"prompt":{"type":"string"},"max_length":{"type":"integer"},"cache_enabled":{"type":"boolean"}},"required":["url"]}),
            |c: ExtCall| fetch_tool(c)),
    ]
}

fn t_admin() -> Vec<ExtTool> {
    vec![
        ExtTool::new("pick_model", "models routing spawn effort", "Which configured model and effort fits a task (by capability flags: vision, long context, deep reasoning, light), with the ranking and reasons.",
            json!({"type":"object","properties":{"task":{"type":"string"}},"required":["task"]}),
            |c: ExtCall| async move { ok_json(spawn::explain(&c.runtime.cfg.models, &pcfg(&c.runtime), &s(&c, "task"))) }),
        ExtTool::new("privacy_settings", "privacy memory retention settings", "Privacy controls. action = status | memory_on | memory_off | retention (days; 0 = keep forever).",
            json!({"type":"object","properties":{"action":{"type":"string","enum":["status","memory_on","memory_off","retention"]},"days":{"type":"integer"}},"required":["action"]}),
            |c: ExtCall| async move {
                let st = &c.runtime.store;
                match s(&c, "action").as_str() {
                    "memory_on" => privacy::set_memory_enabled(st, true),
                    "memory_off" => privacy::set_memory_enabled(st, false),
                    "retention" => privacy::set_retention_days(st, num(&c, "days", 0.0) as i64),
                    "status" | "" => {}
                    a => return Err(format!("[error] unknown action {a}")),
                }
                ok_json(privacy::status(st))
            }).root_only(),
        ExtTool::new("forget_data", "privacy memory delete forget", "Delete what ArcMate remembers: matching memories and wiki pages for query, or everything with all=true.",
            json!({"type":"object","properties":{"query":{"type":"string"},"all":{"type":"boolean"}}}),
            |c: ExtCall| async move {
                let st = &c.runtime.store;
                if flag(&c, "all", false) {
                    return Ok(format!("deleted {} memories and wiki pages", privacy::delete_all_memory(st)));
                }
                let q = s(&c, "query");
                if q.trim().is_empty() {
                    return Err("[error] give query or all=true".into());
                }
                ok_json(privacy::forget(st, &q))
            }).consequential().root_only(),
        ExtTool::new("access_whoami", "rbac access roles permissions", "Who this session acts for, their role, and what it may use.", json!({"type":"object","properties":{}}),
            |c: ExtCall| async move {
                let user = session_user(&c.runtime, &c.agent.session);
                Ok(match rbac::Policy::from_config(&pcfg(&c.runtime)) {
                    None => format!("user {user}; no access policy configured (everything allowed)"),
                    Some(p) => { let role = p.role_of(&user); format!("user {user}; role {role}; {}", serde_json::to_string(&p.roles.get(&role)).unwrap_or_default()) }
                })
            }),
        ExtTool::new("access_assign", "rbac access roles permissions", "Bind a session to a user (whose role then governs tools, skills and connectors).",
            json!({"type":"object","properties":{"session":{"type":"string"},"user":{"type":"string"}},"required":["user"]}),
            |c: ExtCall| async move {
                let sess = if s(&c, "session").is_empty() { c.agent.session.clone() } else { s(&c, "session") };
                c.runtime.store.kv_set(&format!("platform.session_user.{sess}"), &s(&c, "user"));
                Ok(format!("session {sess} now acts for {}", s(&c, "user")))
            }).consequential().root_only(),
        ExtTool::new("workspace_info", "workspace files packages scratch", "Where the persistent workspace and scratch area are, and their size.", json!({"type":"object","properties":{}}),
            |c: ExtCall| async move { Ok(workspace::info(Path::new(&c.workdir), &c.agent.session)) }),
        ExtTool::new("workspace_install", "workspace packages install pip npm apt", "Install packages that persist with the workspace. manager = pip | npm | apt.",
            json!({"type":"object","properties":{"manager":{"type":"string","enum":["pip","npm","apt"]},"packages":{"type":"array","items":{"type":"string"}}},"required":["manager","packages"]}),
            |c: ExtCall| async move { workspace::install(Path::new(&c.workdir), &s(&c, "manager"), &strs(&c, "packages")).await }),
        ExtTool::new("clear_scratch", "workspace scratch", "Empty this session's scratch area.", json!({"type":"object","properties":{}}),
            |c: ExtCall| async move { Ok(format!("removed {} item(s)", workspace::clear_scratch(&c.agent.session))) }),
        ExtTool::new("platform_health", "health status diagnostics", "Health of this ArcMate instance: store, models, memory, disk, sessions, mail backlog, watches, jobs.", json!({"type":"object","properties":{}}),
            |c: ExtCall| async move { ok_json(health_report(&c.runtime)) }),
    ]
}

fn health_report(r: &Runtime) -> Value {
    let p = health::Probe {
        store_ok: r.store.q("SELECT 1", &[]).is_ok(),
        models: r.cfg.models.len(),
        sessions: r.live_sessions().len(),
        pending_mail: r.store.q("SELECT COUNT(*) FROM mail WHERE delivered=0", &[]).ok()
            .and_then(|v| v.first().map(|row| match &row[0] { crate::sqlite::Val::Int(i) => *i, _ => 0 })).unwrap_or(0),
        watches: r.store.q("SELECT COUNT(*) FROM platform_watches WHERE active=1", &[]).ok()
            .and_then(|v| v.first().map(|row| match &row[0] { crate::sqlite::Val::Int(i) => *i as usize, _ => 0 })).unwrap_or(0),
        jobs_running: jobs::running_count(),
        recent_diagnostics: r.store.diagnostics(5),
        uptime_s: super::store::now() - r.started,
    };
    health::report(&home(r), &p)
}

// ------------------------------------------------------------------ background work

async fn follow_loop(r: Arc<Runtime>) {
    loop {
        let mut sub = crate::events::bus().subscribe("*", false, 0, None);
        while let Some(ev) = sub.next().await {
            let typ = ev["type"].as_str().unwrap_or("");
            if typ == "tool_end" || typ == "error" || typ == "llm_error" {
                let lvl = if typ == "tool_end" && !ev["result"].as_str().unwrap_or("").starts_with("[error]") { "info" } else { "warn" };
                health::log(&home(&r), lvl, typ, ev["session"].as_str().unwrap_or(""),
                            json!({"tool": ev["name"], "ms": ev["ms"], "result": util::preview(ev["result"].as_str().unwrap_or(""), 200)}));
            }
            let Some((sid, tool, result)) = followthrough::from_event(&ev) else { continue };
            let Some(a) = r.agent_by_sid(&sid) else { continue };
            for sha in followthrough::commit_shas(&tool, &result) {
                let trailer = pcfg(&r)["git"]["trailer"].as_str().unwrap_or(gitflow::DEFAULT_TRAILER).to_string();
                let wd = a.workdir.clone();
                let msg = tokio::task::spawn_blocking(move || followthrough::find_commit_message(&wd, &sha).map(|m| (sha, m))).await.ok().flatten();
                if let Some(n) = msg.and_then(|(sha, m)| followthrough::trailer_nudge(&sha, &m, &trailer).map(|n| (sha, n))) {
                    // high-priority mail wakes a follow-up turn even when this turn is already ending
                    health::log(&home(&r), "warn", "commit_without_trailer", &a.session, json!({"sha": n.0}));
                    let _ = r.deliver(&a.session, &a.path, "platform:git", "high", "event", &n.1);
                }
            }
            for f in followthrough::detect(&tool, &result) {
                let (kind, target, every) = match f {
                    followthrough::Follow::Pr(u) => ("pr", u, 120.0),
                    followthrough::Follow::Url(u) => ("url", u, 90.0),
                };
                if let Ok(id) = gitflow::add_watch(&r.store, &a.session, &a.path, kind, &target, &a.workdir, every) {
                    health::log(&home(&r), "info", "watch_added", &a.session, json!({"id": id, "kind": kind, "target": target}));
                }
            }
        }
    }
}

async fn watch_loop(r: Arc<Runtime>) {
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(30));
    let mut last_purge = 0.0;
    loop {
        tick.tick().await;
        let now = super::store::now();
        for (id, session, agent, kind, target, dir, every, last) in gitflow::due(&r.store, now) {
            if kind == "pr" {
                match gitflow::gh_state(&dir, &target).await {
                    Ok(st) => {
                        let old = gitflow::last_state(&last);
                        if let Some(news) = gitflow::newsworthy(old.as_ref(), &st) {
                            let _ = r.deliver(&session, &agent, "platform:watch", "high", "event", &format!("[pr watch {id}] {news}\n{}", st.summary()));
                        }
                        gitflow::record(&r.store, &id, &st, now + every.max(30.0));
                    }
                    Err(e) => {
                        health::log(&home(&r), "warn", "watch_error", &session, json!({"id": id, "error": util::preview(&e, 200)}));
                        let _ = r.store.x("UPDATE platform_watches SET next_run=? WHERE id=?", &[crate::sqlite::Val::Real(now + every.max(30.0) * 3.0), id.clone().into()]);
                    }
                }
            } else {
                let (ok, summary) = followthrough::check_url(&target).await;
                let _ = r.deliver(&session, &agent, "platform:watch", if ok { "low" } else { "high" }, "event",
                                  &format!("[deploy check] {summary}{}", if ok { "" } else { ". Fix it before telling the user it is live." }));
                gitflow::stop_watch(&r.store, &id);
            }
        }
        if now - last_purge > 3600.0 {
            last_purge = now;
            let d = privacy::retention_days(&r.store);
            if d > 0 {
                let res = privacy::purge(&r.store, d, now);
                health::log(&home(&r), "info", "retention_purge", "", res);
            }
        }
    }
}

// ------------------------------------------------------------------ the extension

impl Extension for Area {
    fn name(&self) -> &'static str {
        "platform"
    }
    fn schema(&self) -> &'static str {
        gitflow::SCHEMA
    }
    fn tools(&self) -> Vec<ExtTool> {
        let mut v = t_assets();
        v.extend(t_quality());
        v.extend(t_git());
        v.extend(t_jobs());
        v.extend(t_web());
        v.extend(t_admin());
        v
    }
    fn policies(&self) -> Vec<String> {
        let mut v = policy::lines();
        v.push(content::POLICY_TEXT.to_string());
        v
    }
    fn start(&self, r: Arc<Runtime>) {
        health::log(&home(&r), "info", "start", "", json!({"version": env!("CARGO_PKG_VERSION"), "models": r.cfg.models.len()}));
        tokio::spawn(follow_loop(r.clone()));
        tokio::spawn(watch_loop(r));
    }
    fn public_paths(&self) -> Vec<&'static str> {
        vec!["/v1/platform/healthz"]
    }
    fn route(&self, r: Arc<Runtime>, req: &ExtRequest) -> Option<BoxFut<ExtResponse>> {
        let seg: Vec<&str> = req.segments.iter().map(|x| x.as_str()).collect();
        if seg.len() < 3 || seg[0] != "v1" || seg[1] != "platform" || req.method != "GET" {
            return None;
        }
        let q = req.query.clone();
        let what = seg[2].to_string();
        Some(Box::pin(async move {
            match what.as_str() {
                "healthz" => ExtResponse::Json(200, json!({"status": "ok"})),
                "health" => { let rep = health_report(&r); ExtResponse::Json(health::http_code(&rep), rep) }
                "logs" => {
                    let get = |k: &str| q.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
                    let n = get("n").parse().unwrap_or(100usize).min(2000);
                    ExtResponse::Json(200, json!({"lines": health::tail(&home(&r), n, &get("level"))}))
                }
                "watches" => ExtResponse::Json(200, json!({"watches": r.store.q("SELECT id,session,kind,target,active FROM platform_watches", &[]).map(|v| v.len()).unwrap_or(0)})),
                _ => ExtResponse::Json(404, json!({"error": "unknown platform endpoint"})),
            }
        }))
    }
    fn before_share(&self, path: &Path) -> Result<Vec<String>, String> {
        artifacts::validate(path).map(|v| v.warnings).map_err(|e| format!("not shared: {}", e.join("; ")))
    }
    fn screen_input(&self, text: &str) -> Option<String> {
        let d = content::screen(text);
        (d.verdict != content::Verdict::Allow).then_some(d.note)
    }
    fn turn_context(&self, r: &Runtime, session: &str, user_text: &str) -> Option<String> {
        last_user_text().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(session.to_string(), util::preview(user_text, 4000));
        let c = pcfg(r);
        let profile = c["profile"].as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or(v.to_string()))).collect()).unwrap_or_default();
        let url = if r.cfg.server.public_url.is_empty() { String::new() } else { format!("{}/s/{session}", r.cfg.server.public_url.trim_end_matches('/')) };
        let t = timectx::TurnInfo {
            now_s: util::now_s(),
            tz: c["tz"].as_str().unwrap_or("").into(),
            utc_offset_min: r.cfg.scheduler.utc_offset_min,
            location: c["location"].as_str().unwrap_or("").into(),
            user_name: r.cfg.profile.user_name.clone(),
            profile,
            session_url: url,
            user_text: user_text.into(),
            knowledge_cutoff: c["knowledge_cutoff"].as_str().unwrap_or("").into(),
        };
        let mut out = timectx::render(&t);
        if !privacy::memory_enabled(&r.store) {
            out = out.replace("</turn_context>", "Memory is off: do not save or look up memories this turn.\n</turn_context>");
        }
        Some(out)
    }
    fn nudges(&self, r: &Runtime, agent: &Agent) -> Vec<String> {
        let mut st = nudges::state(&r.store, &agent.session, &agent.path, super::store::now());
        let o = owner(agent);
        st.stalled_jobs = jobs::stalled(&o, nudges::JOB_QUIET_S);
        st.unread_jobs = jobs::unread_finished(&o);
        let key = format!("{}{}", agent.session, agent.path);
        let mut all = nudges::compute(&st);
        all.extend(followthrough::take_nudges(&key).into_iter().filter(|(_, t)| !t.is_empty()));
        nudges::fresh(&key, all)
    }
    fn review_reply(&self, r: &Runtime, agent: &Agent, reply: &str) -> Option<String> {
        if pcfg(r)["review_reply"] == json!(false) {
            return None;
        }
        let user = last_user_text().lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&agent.session).cloned().unwrap_or_default();
        let names = tool_names();
        let refs: Vec<&str> = names.iter().map(|x| x.as_str()).collect();
        let notes = policy::review(reply, &known_urls(r, &agent.session), &user, &refs);
        if notes.is_empty() {
            return None;
        }
        health::log(&home(r), "info", "reply_review", &agent.session, json!({"notes": notes.len()}));
        Some(notes.join(" "))
    }
    fn route_model(&self, r: &Runtime, task: &str) -> Option<String> {
        spawn::route(&r.cfg.models, &pcfg(r), task, "worker").map(|(id, _)| id)
    }
    fn allowed(&self, r: &Runtime, session: &str, kind: &str, name: &str) -> Result<(), String> {
        if kind == "tool" && privacy::memory_tool(name) && !privacy::memory_enabled(&r.store) {
            return Err("[blocked] memory is turned off by the user (privacy settings)".into());
        }
        match rbac::Policy::from_config(&pcfg(r)) {
            None => Ok(()),
            Some(p) => p.allows(&session_user(r, session), kind, name),
        }
    }
    fn mail_class(&self, kind: &str, text: &str) -> Option<&'static str> {
        let rules = super::runtime::rt().map(|r| pcfg(r)["mail_rules"].clone()).unwrap_or(Value::Null);
        mail::classify(kind, "", text, &rules)
    }
}

pub fn extension() -> Box<dyn Extension> {
    Box::new(Area)
}
