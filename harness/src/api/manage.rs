//! 2026-11-28 Claude-app parity (apps/docs/claude-parity-audit-20261128.md): the per-message switches of
//! /v1/chat/completions (R1-R5, R7, R10, R12-R14, R16) and the settings routes for skills (R6), MCP servers (R7),
//! plugins (R8) and memory (R10). Each item names its source next to the code.

use super::*;
use crate::approvals::{picker_name, Mode};
use crate::orchestrator::{thinking_locked, ChatSwitches};

/// Tools in every chat's allowlist that a message has to turn on (ChatSwitches::hidden hides them otherwise):
/// R2 past-chat search (on unless memory / past_chats is off or the chat is incognito), R13 computer, R14 browser,
/// R16 image search (with Web on).
pub const CHAT_OPTIONAL_TOOLS: [&str; 5] = ["conversation_search", "recent_chats", "computer", "browser", "image_search"];

/// What chat_completions already read from the body.
pub struct MsgSwitches {
    pub incognito: bool,
    pub project: Option<String>,
    pub use_memory: bool,
    pub perm_mode: Option<Mode>,
    pub web: bool,
}

/// R5: Claude's "Create and edit files" off (ha-12111783.txt:21).
pub const FILE_TOOLS_OFF_NOTE: &str = "[Harness note] The user turned file creation and code execution off for this chat: \
you cannot write or edit files or run commands here. Answer in the chat; if the task needs a file or code, say that \
\"Create and edit files\" has to be turned on.";

/// The message box's Output choices (composer.js TEMPLATES) -> how to make that file. Kept next to the question
/// (memory "prompt rules near the question", 2026-11-26 bench5).
pub fn output_note(k: &str) -> Option<&'static str> {
    Some(match k {
        "doc" => "[Harness note] The user picked the Document output: load the docx skill and make a Word document (.docx) of what they ask for.",
        "deck" => "[Harness note] The user picked the Slides output: load the frontend-design skill and make one HTML file, deck.html, in which each slide is a <section class=\"slide\"> sized 1280x720 and no script is needed; the app shows it as an editable deck it can present.",
        "slides" => "[Harness note] The user picked the PowerPoint output: load the pptx skill and make a .pptx deck of what they ask for.",
        "sheet" => "[Harness note] The user picked the Spreadsheet output: load the xlsx skill and make an Excel workbook (.xlsx) for what they ask for.",
        "pdf" => "[Harness note] The user picked the PDF output: load the pdf skill and make a PDF of what they ask for.",
        "page" => "[Harness note] The user picked the Web page output: load the frontend-design skill and build one self-contained HTML page for what they ask for.",
        "dash" => "[Harness note] The user picked the Dashboard output: load the frontend-design skill and build one self-contained HTML dashboard from the data they give or point to.",
        "diagram" => "[Harness note] The user picked the Diagram output: answer with a Mermaid diagram in a ```mermaid block.",
        "react" => "[Harness note] The user picked the React app output: write one React component in a single .jsx file (React only, export default).",
        _ => return None,
    })
}

/// R4: Claude Research (ha-11088861.txt:1, 5-7): several searches that build on each other, different angles, then a
/// cited report. Kept next to the question (memory "prompt rules near the question", 2026-11-26 bench5).
pub const RESEARCH_NOTE: &str = "[Harness note] Research is on for this message (the user chose Research). Load the \
deep-research skill first (load_skill) and follow it. Work as a research task: first write a short plan of the questions to answer and the searches they need; then run several web \
searches and fetches that build on each other, following what you find to new angles and open questions; split \
independent parts across run_subagent (or wide_research when it is in your tools); read the strongest primary \
sources, and note where sources disagree. Finish with a structured report: a short summary first, then sections, and \
a source link for every claim. Say plainly what you could not verify.";

/// R4: "You must have web search turned on for research to function" (ha-11088861.txt:4).
pub const RESEARCH_NO_WEB_NOTE: &str = "[Harness note] The user chose Research, but Web is off for this message, so no \
web search or fetch can run. Say so at the start of the answer and suggest turning Web on; meanwhile research what the \
attached files, the chat's folder and your own knowledge allow, and label what is not from a source.";

/// R3: plan mode (permission-modes.md:291-317).
pub const PLAN_NOTE: &str = "[Harness note] This chat is in plan mode (the user's permission picker): explore with \
read-only tools, change no file and run nothing that changes anything; then present the plan with ExitPlanMode(plan=...) \
for the user to approve.";

/// R10: the memory text a new chat starts with. In a project: the project's own memory, then the account memory unless
/// "Use account memory" is off (ha-9519177.txt:54, ha-14116274.txt:25); outside projects the account memory unless
/// account_memory is false.
pub fn chat_memory_text(mem: &Memory, project: Option<&Memory>, use_memory: bool, mem_tool: bool, account_memory: bool) -> String {
    if !use_memory {
        return String::new();
    }
    let text = |m: &Memory| if mem_tool { m.index_text() } else { m.inject_text() };
    let acc = if account_memory { text(mem) } else { String::new() };
    match project {
        None => acc,
        Some(p) => {
            let pt = text(p);
            if acc.trim().is_empty() || acc.trim() == "# Memory" {
                pt
            } else {
                format!("{pt}\n\n# Account memory (from chats outside this project; read-only in this chat)\n{acc}")
            }
        }
    }
}

fn bool_body(bytes: &Bytes, key: &str) -> Option<bool> {
    serde_json::from_slice::<Value>(bytes).ok().and_then(|v| v.get(key).and_then(Value::as_bool))
}

impl App {
    /// The message's switches, applied to the chat's orchestrator when no run holds it (a message queued into a
    /// running turn keeps the running turn's switches). Returns the notes for next to the question.
    pub(super) async fn apply_switches(&self, sid: &str, user: &str, chat: &Arc<Chat>, body: &Map<String, Value>, m: &MsgSwitches) -> Vec<String> {
        let mut notes = vec![];
        {
            let (s, sid2, inc, proj) = (self.settings.clone(), sid.to_string(), m.incognito, m.project.clone());
            let _ = tokio::task::spawn_blocking(move || crate::tools::pastchats::write_meta(&s, &sid2, inc, proj.as_deref())).await;
        }
        let Ok(mut o) = chat.orch.try_lock() else { return notes };
        // R7: project servers the user approved while a turn ran start now, in this chat (ha-11725091.txt:7-11)
        let todo: Vec<String> = std::mem::take(&mut *chat.mcp_todo.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        for server in todo {
            let folder = PathBuf::from(&chat.workdir);
            // M1: a server the user signed in to meanwhile is any scope; a project server still needs its approval
            let project = crate::mcp::configured(&self.settings, Some(&folder)).servers.iter()
                .any(|c| c.name == server && c.scope == crate::mcp::Scope::Project);
            if project && crate::mcp::approval(&self.settings, &folder, &server) != Some(true) {
                continue;
            }
            let mut reg = (*o.tools).clone();
            reg.retain_mcp(|t| t.server != server);
            let row = match crate::mcp::connect_one(&self.settings, &folder, &server).await {
                Ok((st, row)) => {
                    reg = reg.with_mcp(st.tools);
                    row
                }
                Err(e) => json!({"name": server, "scope": if project { "project" } else { "user" }, "status": crate::mcp::error_status(&e),
                                 "error": e, "tools": []}),
            };
            bus().emit(sid, "mcp_status", data!("server" => server.clone(), "status" => row["status"].clone()));
            {
                let mut rows = chat.mcp.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                rows.retain(|r| r["name"] != json!(server));
                rows.push(row);
            }
            *o.tctx.mcp_tools.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = reg.mcp_tools().to_vec();
            o.tools = Arc::new(reg);
        }
        let mut sw = ChatSwitches::default();
        // R1 body `thinking: false` (ha-8664678.txt:23-34); at xhigh / max thinking stays on (:27)
        if body.get("thinking") == Some(&Value::Bool(false)) {
            sw.thinking_off = true;
            if thinking_locked(&o.effort.reasoning_effort) {
                bus().emit(sid, "notice", data!("kind" => "thinking_locked",
                    "text" => "Thinking stays on at Extra high and Max effort; pick High or lower to turn it off."));
            }
        }
        // R5 body `file_tools: false` (ha-12111783.txt:21)
        if body.get("file_tools") == Some(&Value::Bool(false)) {
            sw.hidden.extend(ChatSwitches::code_tools(false).into_iter().map(String::from));
            notes.push(FILE_TOOLS_OFF_NOTE.to_string());
        }
        // R12: the sandbox is down: no code tools; the path-checked file tools and web tools stay (ha-14479288.txt:40)
        if let Some(why) = o.sandbox_down.clone() {
            sw.hidden.extend(ChatSwitches::code_tools(true).into_iter().map(String::from));
            notes.push(format!("[Harness note] The code sandbox is down for this chat ({}), so shell and code tools are off. \
                                The file tools (read, write, edit inside the chat's folder) and the web tools still work; if the \
                                task needs code to run, say so.", why.chars().take(200).collect::<String>()));
        }
        // R2: past-chat search is off with memory off for the chat (ha-11817273.txt:82), incognito (:21-22) or the
        // "Search and reference chats" switch (body past_chats false, :17-18)
        let past = m.use_memory && body.get("past_chats") != Some(&Value::Bool(false));
        if !past {
            sw.hidden.extend(["conversation_search".to_string(), "recent_chats".to_string()]);
        }
        if !m.use_memory {
            sw.hidden.insert("memory".into()); // ha-11817273.txt:44-46: nothing used from or saved to memory
        }
        // R7 body `mcp_off`: connectors switched off for this chat (ha-11176164.txt:64-68)
        for n in body.get("mcp_off").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            sw.mcp_off.insert(crate::mcp::sanitize(n));
            sw.mcp_off.insert(n.to_string());
        }
        // R7 per-tool choices (ha-11176164.txt:56-60): never = not offered; allow / ask = permission rules
        for (tool, p) in crate::mcp::tool_permissions(&self.settings) {
            match p.as_str() {
                Some("never") => { sw.hidden.insert(tool); }
                Some(k @ ("allow" | "ask")) => sw.tool_rules.push((k.to_string(), tool)),
                _ => {}
            }
        }
        // R13 body `computer_use: true` (ha-14128542.txt), Windows only
        let computer = body.get("computer_use") == Some(&Value::Bool(true)) && cfg!(windows);
        if !computer {
            sw.hidden.insert("computer".into());
        }
        // R14 body `browser: "pane" | "chrome" | "auto"`. 2026-11-28: "auto" = the preferred browser, chosen by the app's
        // broker (apps/desktop/browser.cjs run: no target -> Settings "Browser for the agent"). The desktop UI sends it on
        // every message unless the owner turned browser use off: Claude uses the built-in browser by default, no per-task
        // switch (ha-16607400:1-8; ha-15520349:99; ha-14128542: connectors first, then the browser, then the screen).
        let browser = s_val(body.get("browser")).filter(|b| b == "pane" || b == "chrome" || b == "auto");
        if browser.is_none() {
            sw.hidden.insert("browser".into());
        } else {
            // the app's own browser is the user's browser; the headless web_browser (tools/browser.rs) is for serve/CLI
            sw.hidden.insert("web_browser".into());
        }
        if !m.web {
            sw.hidden.insert("web_browser".into());
        }
        // R16: image results only with Web on (ha-10684626.txt:37-44, "Stay offline")
        if !m.web || !self.settings.web.fetch_enabled {
            sw.hidden.insert("image_search".into());
        }
        // MCP tools of servers switched off for the chat count as hidden for subagents too
        let mut hidden_all = sw.hidden.clone();
        hidden_all.extend(o.tools.mcp_tools().iter().filter(|t| sw.hides(&t.name)).map(|t| t.name.clone()));
        o.switches = sw;
        {
            let mut st = o.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            st.hidden_tools = hidden_all;
            st.past_chats = past.then(|| crate::tools::pastchats::PastChatScope {
                user: user.to_string(), chat_id: crate::tools::pastchats::chat_id(sid), project: m.project.clone() });
            st.browser_target = browser;
            st.computer_use = computer;
        }
        // R3 body `permission_mode` (permission-modes.md:17-23; ha-16761823.txt:36-39; ha-13345190.txt:65-89)
        if let Some(pm) = m.perm_mode {
            let prev = self.gate.session_mode(sid);
            let (_, unisolated) = self.gate.set_session_mode(sid, Some(pm));
            let was_plan = prev.unwrap_or(self.gate.mode) == Mode::Plan;
            if prev != Some(pm) {
                bus().emit(sid, "permission_mode", data!("mode" => picker_name(pm), "by" => "picker"));
                let mut st = o.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if pm == Mode::Plan && !was_plan {
                    st.plan_mode = true;
                } else if pm != Mode::Plan && was_plan {
                    st.plan_mode = false;
                }
            }
            if pm == Mode::Plan && o.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode {
                notes.push(PLAN_NOTE.to_string());
            }
            if pm == Mode::BypassPermissions && unisolated && prev != Some(pm) {
                // ENG2-12-15: auto needs isolated commands; here it runs as Manual (said once, when it is picked)
                bus().emit(sid, "notice", data!("kind" => "auto_not_isolated", "text" => "Auto is not available in this chat: commands \
                    would run on this computer outside the WSL sandbox, so every risky action still asks (Manual)."));
            }
        }
        // 2026-11-28 body `output`: the message box's Output (Claude: "select Output in the message box and choose a
        // template", ha-17153992:54). How each is made used to be pasted into the user's box; it is a note here instead.
        if let Some(n) = body.get("output").and_then(Value::as_str).and_then(output_note) {
            notes.push(n.to_string());
        }
        // R4 body `research: true`
        if !is_falsy(body.get("research")) {
            notes.push(if m.web { RESEARCH_NOTE } else { RESEARCH_NO_WEB_NOTE }.to_string());
        }
        notes
    }

    // ------------------------------------------------------------ R6 skills

    pub(super) fn skill_enabled(&self, name: &str, bytes: &Bytes) -> Response<Body> {
        let Some(on) = bool_body(bytes, "enabled") else { return json_resp(400, json!({"error": "body must be {\"enabled\": true|false}"})) };
        if self.skills_all().get(name).is_none() {
            return json_resp(404, json!({"error": format!("no skill called {name}")}));
        }
        match crate::skillmgr::set_enabled(&self.settings, name, on) {
            Ok(()) => json_resp(200, json!({"ok": true, "name": name, "enabled": on, "note": "applies to new chats"})),
            Err(e) => err_obj(500, &e, "error"),
        }
    }

    pub(super) async fn skill_install(&self, h: &HeaderMap, bytes: &Bytes) -> Response<Body> {
        let ct = header(h, "content-type").unwrap_or("");
        let data: Vec<u8> = if ct.starts_with("multipart/form-data") {
            match parse_multipart(ct, bytes).and_then(|ps| ps.into_iter().find(|p| p.filename.is_some())) {
                Some(p) => p.data,
                None => return json_resp(400, json!({"error": "no file in the form"})),
            }
        } else {
            bytes.to_vec()
        };
        let all = self.skills_all();
        let taken: Vec<String> = all.all().iter().filter(|s| s.source != crate::skills::SkillSource::User).map(|s| s.name.clone()).collect();
        let settings = self.settings.clone();
        let res = tokio::task::spawn_blocking(move || crate::skillmgr::install_zip(&settings, &data, &taken)).await;
        match res {
            Ok(Ok(name)) => {
                self.rebuild_skills();
                let row = self.skills_all().ui_rows_with(&crate::skillmgr::disabled(&self.settings)).as_array()
                    .and_then(|a| a.iter().find(|r| r["name"] == json!(name)).cloned()).unwrap_or(Value::Null);
                json_resp(200, json!({"ok": true, "name": name, "skill": row}))
            }
            Ok(Err(crate::skillmgr::InstallError(st, msg))) => json_resp(st, json!({"error": msg})),
            Err(e) => err_obj(500, &format!("install task failed: {e}"), "error"),
        }
    }

    pub(super) fn skill_delete(&self, name: &str) -> Response<Body> {
        let all = self.skills_all();
        let Some(sk) = all.get(name) else { return json_resp(404, json!({"error": format!("no skill called {name}")})) };
        if sk.source != crate::skills::SkillSource::User {
            // ha-12512180.txt:89: only custom skills you uploaded can be deleted
            return json_resp(403, json!({"error": format!("{name} is not an uploaded skill; it can be turned off but not deleted")}));
        }
        match crate::skillmgr::delete(&self.settings, &sk.path) {
            Ok(()) => {
                let _ = crate::skillmgr::set_enabled(&self.settings, name, true);
                self.rebuild_skills();
                json_resp(200, json!({"ok": true}))
            }
            Err(e) => err_obj(500, &e, "error"),
        }
    }

    pub(super) fn skill_files(&self, name: &str) -> Response<Body> {
        let all = self.skills_all();
        let Some(sk) = all.get(name) else { return json_resp(404, json!({"error": format!("no skill called {name}")})) };
        json_resp(200, json!({"name": name, "files": crate::skillmgr::files(&sk.path)}))
    }

    pub(super) fn skill_file(&self, name: &str, q: &HashMap<String, String>) -> Response<Body> {
        let all = self.skills_all();
        let Some(sk) = all.get(name) else { return json_resp(404, json!({"error": format!("no skill called {name}")})) };
        let rel = q.get("path").cloned().unwrap_or_default();
        match crate::skillmgr::file_text(&sk.path, &rel) {
            Ok(t) => json_resp(200, json!({"name": name, "path": rel, "text": t})),
            Err((st, e)) => json_resp(st, json!({"error": e})),
        }
    }

    // ------------------------------------------------------------ R7 MCP servers

    /// GET /mcp/servers: the user and plugin servers (no project ones) with status, and the tool count and error
    /// seen in this user's open chats.
    pub(super) fn mcp_servers(&self, h: &HeaderMap) -> Response<Body> {
        let user = self.user_of(h, &Map::new());
        let mut v = crate::mcp::listing(&self.settings, None);
        let live: Vec<Value> = {
            let chats = self.chats.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let su = self.session_user.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            chats.iter().filter(|(sid, _)| su.get(*sid).is_some_and(|u| *u == user))
                .flat_map(|(_, c)| c.mcp.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()).collect()
        };
        let perms = crate::mcp::tool_permissions(&self.settings);
        let conf = crate::mcp::configured(&self.settings, None).servers;
        for r in v["servers"].as_array_mut().into_iter().flatten() {
            let name = r["name"].clone();
            r["enabled"] = json!(r["status"] != json!("disabled"));
            if let Some(l) = live.iter().find(|l| l["name"] == name && l["status"] != json!("disabled")) {
                r["status"] = l["status"].clone();
                r["tools"] = l["tools"].clone();
                r["error"] = l.get("error").cloned().unwrap_or(json!(""));
            }
            // M1: a server that signs in with OAuth carries its sign-in state; "needs_auth" when its last answer was a
            // 401 / 403 (mcp.md:1057-1061), "signed_in" when a chat saw needs_auth and the user has signed in since
            // (it connects in that chat's next message)
            if let Some(c) = conf.iter().find(|c| json!(c.name) == name).filter(|c| crate::mcp_oauth::oauth_capable(c)) {
                let a = crate::mcp_oauth::status(&self.settings, &c.url);
                if r["status"] != json!("disabled") {
                    if a["needs_auth"] == json!(true) {
                        r["status"] = json!("needs_auth");
                        r["error"] = a["reason"].clone();
                    } else if r["status"] == json!("needs_auth") && a["signed_in"] == json!(true) {
                        r["status"] = json!("signed_in");
                        r["error"] = json!("");
                    }
                }
                r["oauth"] = json!(true);
                r["auth"] = a;
            }
            r["tool_count"] = json!(r["tools"].as_array().map(|a| a.len()).unwrap_or(0));
            let tp: Map<String, Value> = r["tools"].as_array().into_iter().flatten().filter_map(Value::as_str)
                .filter_map(|t| perms.get(t).map(|p| (t.to_string(), p.clone()))).collect();
            r["tool_permissions"] = Value::Object(tp);
        }
        json_resp(200, v)
    }

    pub(super) fn mcp_server_put(&self, name: &str, bytes: &Bytes) -> Response<Body> {
        let b = match self.json_body(bytes) { Ok(b) => b, Err(r) => return r };
        let entry = match crate::mcp::app_entry(name, &b) { Ok(e) => e, Err(e) => return json_resp(400, json!({"error": e})) };
        let url = entry.get("url").and_then(Value::as_str).map(str::to_string);
        match crate::mcp::put_user_server(&self.settings, name, entry) {
            Ok(()) => {
                // a pre-registered OAuth client's secret goes with the sign-in, never into the config (mcp.md:1146-1190)
                if let (Some(u), Some(sec)) = (url, b.get("client_secret").and_then(Value::as_str)) {
                    if let Err(e) = crate::mcp_oauth::set_client_secret(&self.settings, &u, sec) {
                        return err_obj(500, &e, "error");
                    }
                }
                json_resp(200, json!({"ok": true, "name": name, "note": "starts in new chats"}))
            }
            Err(e) => err_obj(500, &e, "error"),
        }
    }

    pub(super) fn mcp_server_delete(&self, name: &str) -> Response<Body> {
        // mcp.md:245: removing a remote server also deletes the OAuth tokens and client registration stored for it
        let url = crate::mcp::user_server(&self.settings, name).filter(|c| c.scope == crate::mcp::Scope::User && c.transport != "stdio").map(|c| c.url);
        match crate::mcp::delete_user_server(&self.settings, name) {
            Ok(true) => {
                if let Some(u) = url {
                    crate::mcp_oauth::forget(&self.settings, &u);
                }
                json_resp(200, json!({"ok": true}))
            }
            Ok(false) => json_resp(404, json!({"error": format!("no user server called {name} (project and plugin servers are not removed here)")})),
            Err(e) => err_obj(500, &e, "error"),
        }
    }

    pub(super) fn mcp_server_enabled(&self, name: &str, bytes: &Bytes) -> Response<Body> {
        let Some(on) = bool_body(bytes, "enabled") else { return json_resp(400, json!({"error": "body must be {\"enabled\": true|false}"})) };
        let valid_plugin = name.strip_prefix("plugin:").is_some_and(|rest| {
            let mut parts = rest.split(':');
            let p = parts.next().unwrap_or("");
            let s = parts.next().unwrap_or("");
            parts.next().is_none()
                && !p.is_empty()
                && !s.is_empty()
                && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                && crate::mcp::server_name_ok(s)
        });
        if !crate::mcp::server_name_ok(name) && !valid_plugin {
            return json_resp(400, json!({"error": "not a server name"}));
        }
        match crate::mcp::set_server_enabled(&self.settings, name, on) {
            Ok(()) => json_resp(200, json!({"ok": true, "name": name, "enabled": on, "note": "applies to new chats"})),
            Err(e) => err_obj(500, &e, "error"),
        }
    }

    pub(super) fn mcp_tool_permission(&self, bytes: &Bytes) -> Response<Body> {
        let b = match self.json_body(bytes) { Ok(b) => b, Err(r) => return r };
        let tool = s_val(b.get("tool")).unwrap_or_default();
        let perm = b.get("permission").and_then(Value::as_str);
        match crate::mcp::set_tool_permission(&self.settings, &tool, perm) {
            Ok(()) => json_resp(200, json!({"ok": true, "tool": tool, "permission": perm, "note": "applies from the next message"})),
            Err(e) => json_resp(400, json!({"error": e})),
        }
    }

    // ------------------------------------------------------------ M1 OAuth sign-in for remote servers

    /// POST /mcp/servers/{name}/auth/start -> {"authorize_url"}: the UI opens it in the system browser; the service
    /// sends the browser back to GET /mcp/oauth/callback on this harness (mcp.md:1088-1100, the /mcp sign-in).
    pub(super) async fn mcp_auth_start(&self, name: &str) -> Response<Body> {
        let Some(cfg) = crate::mcp::user_server(&self.settings, name) else {
            return json_resp(404, json!({"error": format!("no user or plugin server called {name}")}));
        };
        match crate::mcp_oauth::start(&self.settings, &cfg).await {
            Ok(url) => json_resp(200, json!({"ok": true, "name": name, "authorize_url": url,
                "redirect_uri": crate::mcp_oauth::redirect_uri(&self.settings), "expires_in": crate::mcp_oauth::FLOW_TTL.as_secs()})),
            Err(e) => json_resp(400, json!({"error": crate::gates::redact_tokens(&e).0})),
        }
    }

    /// GET /mcp/oauth/callback?code&state: the end of the browser sign-in. Reachable without the API token (api.rs
    /// guard); only a state this harness issued, once, within 10 minutes. Open chats that saw the server need sign-in
    /// connect it before their next message.
    pub(super) async fn mcp_oauth_callback(&self, q: &HashMap<String, String>) -> Response<Body> {
        let (st, page) = match crate::mcp_oauth::finish(&self.settings, q).await {
            Ok((server, _)) => {
                let chats: Vec<(String, Arc<Chat>)> = self.chats.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().map(|(k, c)| (k.clone(), c.clone())).collect();
                for (sid, c) in chats {
                    let has = c.mcp.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|r| r["name"] == json!(server) && r["status"] != json!("connected"));
                    if has {
                        let mut todo = c.mcp_todo.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        if !todo.contains(&server) {
                            todo.push(server.clone());
                        }
                        bus().emit(&sid, "mcp_auth", data!("server" => server.clone(), "status" => "signed_in"));
                    }
                }
                (200, crate::mcp_oauth::callback_page(true, "Signed in, you can close this tab."))
            }
            Err(e) => (400, crate::mcp_oauth::callback_page(false, &crate::gates::redact_tokens(&e).0)),
        };
        Response::builder().status(st).header("content-type", "text/html; charset=utf-8")
            .header("content-security-policy", "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'")
            .header("cache-control", "no-store").header("referrer-policy", "no-referrer").header("x-content-type-options", "nosniff")
            .body(full(page)).unwrap()
    }

    /// POST /mcp/servers/{name}/logout: revoke where the service supports RFC 7009, then delete the tokens and the
    /// client registration (mcp.md:245, 1119, `claude mcp logout`).
    pub(super) async fn mcp_logout(&self, name: &str) -> Response<Body> {
        let Some(cfg) = crate::mcp::user_server(&self.settings, name).filter(|c| c.transport != "stdio") else {
            return json_resp(404, json!({"error": format!("no remote user or plugin server called {name}")}));
        };
        json_resp(200, crate::mcp_oauth::logout(&self.settings, &cfg.url, &cfg.headers).await)
    }

    // ------------------------------------------------------------ M2 connectors directory

    /// GET /mcp/directory: remote servers named in the local docs only (each row's `source` is the file:line).
    /// `interactive` = in the Help Center's list of interactive connectors (APP/ha-13454812.txt:20-29) with a URL in the
    /// docs. `auth_documented` false = the docs give the URL but not how it signs in; a 401 at connect then shows the
    /// sign-in. `added` = a user server already has this URL. Adding one is PUT /mcp/servers/{name}.
    pub(super) fn mcp_directory(&self) -> Response<Body> {
        let conf = crate::mcp::configured(&self.settings, None).servers;
        let rows: Vec<Value> = MCP_DIRECTORY.iter().map(|d| {
            let added = conf.iter().any(|c| crate::mcp_oauth::canonical(&c.url) == crate::mcp_oauth::canonical(d.url));
            json!({"name": d.name, "title": d.title, "url": d.url, "transport": d.transport, "description": d.description,
                   "auth": d.auth, "auth_documented": d.auth_documented, "interactive": d.interactive, "source": d.source, "added": added,
                   "setup_url": d.setup_url})
        }).collect();
        // the address the user registers for an "oauth_client" entry (Google: the OAuth client's redirect URI)
        json_resp(200, json!({"servers": rows, "redirect_uri": crate::mcp_oauth::redirect_uri(&self.settings)}))
    }

    // ------------------------------------------------------------ M3 MCP Apps: the view calls its own server

    /// POST /mcp/call {session_id, server, tool, arguments}: a rendered MCP App calls a tool of THAT server (ext-apps
    /// 2026-01-26: tools/call from the view is proxied by the host; only tools with "app" in their visibility; no
    /// cross-server calls). The chat's per-tool choice applies (never refuses, allow runs, ask asks), then the
    /// permission rules and the usual approval for a tool that is not read-only (mcp::approval_reason, must-ask and
    /// destructive tools always ask). The answer is the MCP CallToolResult. Each call is logged as an `mcp_app_call`
    /// event (ext-apps: "Hosts SHOULD log ... View-initiated RPC calls").
    pub(super) async fn mcp_call(&self, h: &HeaderMap, body: Map<String, Value>) -> Response<Body> {
        let sid = s_val(body.get("session_id")).unwrap_or_default();
        if !valid_session_id(&sid) {
            return bad_session_id();
        }
        if !self.owner_ok(h, &sid, &body) {
            return forbidden();
        }
        let Some(chat) = self.chat(&sid) else { return json_resp(404, json!({"error": "no open chat with this session_id"})) };
        let server = s_val(body.get("server")).unwrap_or_default();
        let tool = s_val(body.get("tool")).unwrap_or_default();
        let args = match body.get("arguments") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(o)) => o.clone(),
            Some(_) => return json_resp(400, json!({"error": "arguments must be an object"})),
        };
        let t = chat.tctx.mcp_tools.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(|t| t.server == server && (t.remote == tool || t.name == tool)).cloned();
        let Some(t) = t else {
            return json_resp(404, json!({"error": format!("no tool {tool:?} of the server {server:?} in this chat")}));
        };
        let refuse = |why: String| {
            bus().emit(&sid, "mcp_app_call", data!("server" => server.clone(), "tool" => t.name.clone(), "ok" => false, "refused" => why.clone()));
            json_resp(403, json!({"error": why}))
        };
        if !t.app_visible() {
            return refuse(format!("{} is not callable from the app (its visibility leaves out \"app\")", t.name));
        }
        if chat.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).hidden_tools.contains(&t.name) {
            return refuse(format!("{} is turned off for this chat", t.name));
        }
        let choice = crate::mcp::tool_permissions(&self.settings).get(&t.name).and_then(Value::as_str).map(str::to_string);
        if choice.as_deref() == Some("never") {
            return refuse(format!("{} is set to Never in Settings > Connectors", t.name));
        }
        if self.gate.mode_for(&sid) == crate::approvals::Mode::Plan && !t.read_only {
            return refuse(format!("{} is blocked in Plan Mode (not read-only)", t.name));
        }
        let p = &self.settings.permissions;
        let mut rules = crate::permrules::Rules::from_lists(&p.allow, &p.ask, &p.deny, "");
        // P3-14: merge project .claude/settings.json and .claude/settings.local.json permission rules
        for fname in ["settings.json", "settings.local.json"] {
            let sp = Path::new(&chat.workdir).join(".claude").join(fname);
            if let Ok(raw) = std::fs::read_to_string(&sp) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(po) = v.get("permissions").and_then(Value::as_object) {
                        for (k, kind) in [("allow", crate::permrules::Kind::Allow), ("ask", crate::permrules::Kind::Ask), ("deny", crate::permrules::Kind::Deny)] {
                            if let Some(arr) = po.get(k).and_then(Value::as_array) {
                                for item in arr.iter().filter_map(Value::as_str) {
                                    rules.add(kind, item, &chat.workdir);
                                }
                            }
                        }
                    }
                }
            }
        }
        for raw in self.gate.session_rules(&sid) {
            rules.add(crate::permrules::Kind::Allow, &raw, "");
        }
        let pctx = crate::permrules::PathCtx { cwd: chat.workdir.clone(), home: String::new(), ci: cfg!(windows) };
        let hit = crate::permrules::check(&rules, &t.name, &args, &pctx, &|_| false);
        if let Some(h) = hit.as_ref().filter(|h| h.kind == crate::permrules::Kind::Deny) {
            return refuse(format!("{} is blocked by the permission rule {}", t.name, h.rule));
        }
        let (args, err) = crate::tools::check_args(&t.name, &t.parameters, &args);
        if let Some(e) = err {
            return json_resp(400, json!({"error": e}));
        }
        let allowed = choice.as_deref() == Some("allow") || hit.as_ref().is_some_and(|h| h.kind == crate::permrules::Kind::Allow);
        let mut why = crate::mcp::approval_reason(&t, &args);
        let mut force = false;
        if allowed && why.as_ref().is_some_and(|w| !crate::approvals::is_always_ask(w, &self.settings.gates)) {
            why = None;
        }
        if choice.as_deref() == Some("ask") || hit.as_ref().is_some_and(|h| h.kind == crate::permrules::Kind::Ask) {
            why = Some(why.unwrap_or_else(|| format!("MCP tool {} (server {})", t.name, t.server)));
            force = true;
        }
        if t.requires_interaction {
            // mcp.md:1708-1712: asks on every call, in every mode
            why = Some(why.unwrap_or_else(|| format!("MCP tool {} (server {}) asks before every call", t.name, t.server)));
            force = true;
        }
        if let Some(w) = why {
            let action = format!("The {} app in this chat wants to run {w}", t.server);
            let details = crate::llm::py_dumps(&Value::Object(args.clone())).chars().take(2000).collect::<String>();
            if !self.gate.confirm(&sid, &action, &details, force, None).await {
                return refuse(format!("the user did not allow {}", t.name));
            }
        }
        let timeout = crate::mcp::call_timeout(t.client.timeout_ms, &self.settings, None);
        let idle = crate::mcp::idle_timeout(t.client.is_http(), t.client.timeout_ms);
        let r = t.client.request_idle("tools/call", json!({"name": t.remote, "arguments": Value::Object(args)}), timeout, idle).await;
        eprintln!("[arc-harness] mcp app call: {} {} ok={}", t.server, t.remote, r.is_ok());
        bus().emit(&sid, "mcp_app_call", data!("server" => server.clone(), "tool" => t.name.clone(), "ok" => r.is_ok()));
        match r {
            Ok(mut v) => {
                redact_json_value(&mut v);
                json_resp(200, v)
            }
            Err(e) => json_resp(502, json!({"error": crate::applog::redact_secrets(&e), "status": crate::mcp::error_status(&e)})),
        }
    }

    // ------------------------------------------------------------ R8 plugins

    pub(super) fn plugin_enabled(&self, name: &str, bytes: &Bytes) -> Response<Body> {
        let Some(on) = bool_body(bytes, "enabled") else { return json_resp(400, json!({"error": "body must be {\"enabled\": true|false}"})) };
        match crate::plugins::set_enabled(&self.settings, name, on) {
            Ok(()) => {
                self.rebuild_skills();
                json_resp(200, json!({"ok": true, "name": name, "enabled": on,
                    "note": "skills, agents and MCP servers follow in new chats; a plugin's hooks change after the app restarts"}))
            }
            Err(e) => json_resp(404, json!({"error": e})),
        }
    }

    // ------------------------------------------------------------ R10 memory

    #[allow(clippy::result_large_err)]
    fn memory_of(&self, user: &str, scope: Option<&str>) -> Result<Memory, Response<Body>> {
        match scope.filter(|s| !s.is_empty() && *s != "account") {
            None => Memory::new(&self.settings, user).map_err(|e| err_obj(400, &e, "bad_user")),
            Some(s) => match s.strip_prefix("project:") {
                Some(id) => Memory::for_project(&self.settings, user, id).map_err(|e| err_obj(400, &e, "bad_memory_scope")),
                None => Err(err_obj(400, "scope must be \"account\" or \"project:<id>\"", "bad_memory_scope")),
            },
        }
    }

    /// POST /memory/reset {"scope"?}: Claude's "Reset memory" (ha-11817273.txt:43) deletes every memory, project
    /// memories included; with a scope only that one (account or one project).
    pub(super) fn memory_reset(&self, h: &HeaderMap, bytes: &Bytes) -> Response<Body> {
        let b: Map<String, Value> = serde_json::from_slice::<Value>(bytes).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
        let user = self.user_of(h, &b);
        let scope = s_val(b.get("scope"));
        let mut removed = 0;
        let targets: Vec<Option<String>> = match &scope {
            Some(s) => vec![Some(s.clone())],
            None => {
                // the account memory and every project memory of this user
                let pbase = PathBuf::from(format!("{}_projects", self.settings.paths.memory_dir.trim_end_matches(['/', '\\'])))
                    .join(crate::workspace::safe_name(&user));
                let mut v = vec![None];
                for e in std::fs::read_dir(&pbase).into_iter().flatten().flatten() {
                    let n = e.file_name().to_string_lossy().into_owned();
                    if crate::memory::project_id_ok(&n) && e.file_type().is_ok_and(|f| f.is_dir()) {
                        v.push(Some(format!("project:{n}")));
                    }
                }
                v
            }
        };
        for t in targets {
            let m = match self.memory_of(&user, t.as_deref()) { Ok(m) => m, Err(r) => return r };
            match m.reset() {
                Ok(n) => removed += n,
                Err(e) => return err_obj(500, &e, "error"),
            }
        }
        json_resp(200, json!({"ok": true, "removed": removed, "scope": scope.unwrap_or_else(|| "all".into())}))
    }

    /// GET /memory/topic?file=&scope=: one memory topic file in full (ha-11817273.txt:94).
    pub(super) fn memory_topic(&self, h: &HeaderMap, q: &HashMap<String, String>) -> Response<Body> {
        let user = self.user_of(h, &query_map(q));
        let m = match self.memory_of(&user, q.get("scope").map(String::as_str)) { Ok(m) => m, Err(r) => return r };
        let f = q.get("file").cloned().unwrap_or_default();
        match m.topic(&f) {
            Ok(t) => json_resp(200, json!({"file": f, "text": t})),
            Err(e) => json_resp(if e.starts_with("no such") { 404 } else { 400 }, json!({"error": e})),
        }
    }
}

/// M2: one row of the connectors directory.
pub struct DirEntry {
    pub name: &'static str,
    pub title: &'static str,
    pub url: &'static str,
    pub transport: &'static str,
    pub description: &'static str,
    /// "oauth" | "header" | "none"
    pub auth: &'static str,
    /// the docs say how it signs in (false: only the URL is in the docs)
    pub auth_documented: bool,
    pub interactive: bool,
    pub source: &'static str,
    /// where the user gets what sign-in needs (the client ID and secret, or the token)
    pub setup_url: &'static str,
}

/// M2 / 2026-11-29 owner: "connectors la gmail, gdrive, github nu 3 connector matum pothum". Only servers whose address
/// a source documents: GitHub from CC-20261125/mcp.md:1004-1009 (local docs); Gmail and Google Drive from Google's own
/// Workspace MCP docs (developers.google.com/workspace/gmail/api/reference/mcp, .../drive/api/reference/mcp and
/// .../guides/configure-mcp-servers, read 2026-11-29: Streamable HTTP, generally available, OAuth with the user's own
/// Google Cloud OAuth client ID and secret; no dynamic client registration). auth "oauth_client" = the user enters a
/// client ID and secret (mcp.md:1146-1190 pre-registered client).
pub const MCP_DIRECTORY: [DirEntry; 3] = [
    DirEntry { name: "gmail", title: "Gmail", url: "https://gmailmcp.googleapis.com/mcp/v1", transport: "http",
               description: "Search, read and draft email in your Gmail",
               auth: "oauth_client", auth_documented: true, interactive: false,
               source: "developers.google.com/workspace/gmail/api/reference/mcp; .../guides/configure-mcp-servers",
               setup_url: "https://developers.google.com/workspace/guides/configure-mcp-servers" },
    DirEntry { name: "google-drive", title: "Google Drive", url: "https://drivemcp.googleapis.com/mcp/v1", transport: "http",
               description: "Search, read and create files in your Google Drive",
               auth: "oauth_client", auth_documented: true, interactive: false,
               source: "developers.google.com/workspace/drive/api/reference/mcp; .../guides/configure-mcp-servers",
               setup_url: "https://developers.google.com/workspace/guides/configure-mcp-servers" },
    DirEntry { name: "github", title: "GitHub", url: "https://api.githubcopilot.com/mcp/", transport: "http",
               description: "Repositories, issues and pull requests",
               auth: "header", auth_documented: true, interactive: false, source: "CC mcp.md:1004-1009",
               setup_url: "https://github.com/settings/personal-access-tokens" },
];

/// Recursively redact secrets/tokens in JSON string values (depth-bounded).
pub(crate) fn redact_json_value(v: &mut Value) {
    fn walk(v: &mut Value, depth: usize) {
        if depth > 64 {
            return;
        }
        match v {
            Value::String(s) => {
                let red = crate::applog::redact_secrets(s);
                if red != *s {
                    *s = red;
                }
            }
            Value::Array(a) => {
                for item in a {
                    walk(item, depth + 1);
                }
            }
            Value::Object(m) => {
                for (_, val) in m.iter_mut() {
                    walk(val, depth + 1);
                }
            }
            _ => {}
        }
    }
    walk(v, 0);
}
