//! Port of harness/context.py: assembles the messages for each step and keeps the prompt under the window.
//! Observation masking, Anthropic-style tool-result clearing, Claude Code-style auto-compaction (the user's messages
//! kept verbatim, the rest summarised in chunks) with its thrash guard, and the last-resort minimal context.
//! Messages are OpenAI-style JSON objects, as in Python.

use crate::config::Settings;
use crate::llm::{estimate_tokens, py_dumps, LlmClient, RequestOpts};
use crate::pystr::{splitlines, strip};
use crate::pytext::{py, pyfmt};
use base64::Engine;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::Arc;

pub const PROTECTED_TOOLS: [&str; 1] = ["load_skill"];
pub const AUTO_SUMMARY_TOKENS: i64 = 4096;
pub const THRASH_ROW: i64 = 3;
pub const THRASH_MIN_FRAC: f64 = 0.10;
pub const ATTACHED_KEEP_MESSAGES: usize = 12;
/// A17: stored notes that stay in force for the rest of the chat (denials, unchecked scan pages)
pub const STANDING_NOTE_PREFIXES: [&str; 2] = ["[Harness note] The user has denied", "[Harness note] transcribe_pages could not read"];

/// A19: what the model is told when older messages were dropped to fit the window.
pub fn dropped_note(n: usize) -> String {
    format!("[Harness note] To fit the context window, {n} older message{} (earlier steps and their tool results) were left \
             out. The user's messages and the latest summary are kept; if you need a result from an earlier step, open its \
             file again or redo that step.", if n == 1 { "" } else { "s" })
}

/// A14: base64 runs, data: URLs and inline <svg> blocks of 2,000+ characters replaced by a short stub.
pub fn strip_dense(t: &str) -> String {
    static R: std::sync::OnceLock<(Regex, Regex)> = std::sync::OnceLock::new();
    let (b64, svg) = R.get_or_init(|| (Regex::new(r"(?:data:[\w/+.-]+;base64,)?[A-Za-z0-9+/=\r\n]{2000,}").unwrap(),
                                       Regex::new(r"(?s)<svg\b.{2000,}?</svg>").unwrap()));
    let stub = |n: usize| format!("[dense data removed at compaction: {n} characters]");
    let t = svg.replace_all(t, |c: &regex::Captures| stub(c[0].len()));
    b64.replace_all(&t, |c: &regex::Captures| stub(c[0].len())).into_owned()
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompactionThrashing(pub String);

fn role(m: &Value) -> &str {
    m.get("role").and_then(Value::as_str).unwrap_or("")
}

fn text_of(m: &Value) -> &str {
    m.get("content").and_then(Value::as_str).unwrap_or("")
}

fn is_list(m: &Value) -> bool {
    m.get("content").is_some_and(Value::is_array)
}

/// Python str(m.get("content", "")): what the startswith checks see.
fn content_str(m: &Value) -> String {
    match m.get("content") {
        Some(Value::String(s)) => s.clone(),
        None => String::new(),
        Some(v) => py_dumps(v),
    }
}

fn is_typed_user(m: &Value) -> bool {
    role(m) == "user" && m.get("content").is_some_and(Value::is_string)
}

fn is_summary(m: &Value) -> bool {
    content_str(m).starts_with("[Conversation summary")
}

fn is_image_part(p: &Value) -> bool {
    matches!(p.get("type").and_then(Value::as_str), Some("image_url") | Some("image"))
}

fn int_or(v: Option<&Value>, d: i64) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).filter(|&x| x != 0).unwrap_or(d),
        Some(Value::String(s)) => s.trim().parse().ok().filter(|&x: &i64| x != 0).unwrap_or(d),
        _ => d,
    }
}

fn label_of(p: &Value) -> String {
    p.get("_label").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("image").to_string()
}

pub fn image_stub(p: &Value) -> Value {
    json!({"type": "text", "text": pyfmt(py("context.IMAGE_STUB_FMT"), &[("label", label_of(p).into())])})
}

/// Copy of messages with every image part replaced by its text stub (saved state never stores image bytes).
pub fn stub_images(messages: &[Value]) -> Vec<Value> {
    messages.iter().map(|m| {
        match m.get("content") {
            Some(Value::Array(c)) if c.iter().any(is_image_part) => {
                let mut m = m.clone();
                m["content"] = Value::Array(c.iter().map(|p| if is_image_part(p) { image_stub(p) } else { p.clone() }).collect());
                m
            }
            _ => m.clone(),
        }
    }).collect()
}

/// Give every assistant tool call that has no tool result one (right after the results the step already has), so the
/// history is valid for the chat template and the server. Edits in place; returns how many results were added.
pub fn repair_open_tool_calls(messages: &mut Vec<Value>, text: Option<&str>) -> usize {
    let text = text.unwrap_or_else(|| py("context.INTERRUPTED_RESULT"));
    let (mut added, mut i) = (0, 0);
    while i < messages.len() {
        let m = messages[i].clone();
        i += 1;
        let calls = match m.get("tool_calls") {
            Some(Value::Array(a)) if role(&m) == "assistant" && !a.is_empty() => a.clone(),
            _ => continue,
        };
        let mut done: Vec<Value> = vec![];
        while i < messages.len() && role(&messages[i]) == "tool" {
            done.push(messages[i].get("tool_call_id").cloned().unwrap_or(Value::Null));
            i += 1;
        }
        for tc in calls {
            let cid = tc.get("id").cloned().unwrap_or(Value::Null);
            if done.contains(&cid) {
                continue;
            }
            done.push(cid.clone());
            let name = tc.get("function").and_then(|f| f.get("name")).cloned().unwrap_or(json!("tool"));
            messages.insert(i, json!({"role": "tool", "tool_call_id": cid, "name": name, "content": text}));
            i += 1;
            added += 1;
        }
    }
    added
}

pub fn msg_tokens(m: &Value) -> i64 {
    if let Some(Value::Array(c)) = m.get("content") {
        let mut n = 0;
        for p in c {
            if p.get("type").and_then(Value::as_str) == Some("text") {
                n += estimate_tokens(p.get("text").and_then(Value::as_str).unwrap_or(""));
            } else {
                n += int_or(p.get("_tokens"), 1200); // the tool's estimate; 1,200 = old placeholder cost
            }
        }
        return n + 4;
    }
    let mut n = estimate_tokens(text_of(m));
    if let Some(Value::Array(tcs)) = m.get("tool_calls") {
        for tc in tcs {
            n += match tc.get("function").and_then(|f| f.get("arguments")) {
                Some(Value::String(s)) => estimate_tokens(s),
                None => 0,
                Some(v) => estimate_tokens(&py_dumps(v)),
            };
        }
    }
    if let Some(r) = m.get("reasoning_content").and_then(Value::as_str).filter(|r| !r.is_empty()) {
        n += estimate_tokens(r); // stored thinking goes back on every assistant turn, so it is always counted
    }
    n + 4
}

/// What one attached image is: mime, bytes, label, token estimate.
pub struct Image {
    pub mime: String,
    pub data: Vec<u8>,
    pub label: String,
    pub tokens: i64,
}

pub struct PageImage {
    pub mime: String,
    pub data: Vec<u8>,
    pub label: String,
    pub tokens: i64,
    pub text: String,
}

pub struct Context {
    pub system: String,
    pub skills_index: String,
    pub env_tail: String,
    /// the user's Settings instructions (prompts::instructions_block)
    pub instructions: String,
    pub memory: String,
    pub messages: Vec<Value>,
    pub compactions: i64,
    pub masked: i64,
    pub cleared: i64,
    thrash: i64,
    clear_warned: bool,
    /// server-counted tokens of the last request covering messages[..n]; newer messages are estimated
    anchor: Option<(usize, i64)>,
    settings: Arc<Settings>,
    /// A12: room one step's output needs (the effort's max_tokens + margin); the auto-compact trigger keeps it free
    pub out_reserve: i64,
    /// A11: compact at the next enforce whatever the size (a reply was cut by the window limit)
    pub force_compact: bool,
    /// A8: summarizer calls since the orchestrator last took them: (prompt, completion, cached)
    pub aux_usage: (i64, i64, i64),
    /// A15: the one "summary coming" notice before an auto-compaction was given
    compact_warned: bool,
    /// A18: labels of the images that were in the range the last summary replaced
    pub dropped_images: Vec<String>,
    /// Claude Code hooks (PreCompact runs before a summary: hooks.md:3485-3519)
    pub cmd_hooks: Option<Arc<crate::hooks::CommandHooks>>,
    /// W039-20, SDK-30-291: the chat whose UI hears "compaction_started" before a summary is made
    pub events_session: Option<String>,
    /// PreCompact stdout: extra instructions for the next summary (hooks.md:3517-3519)
    pub summary_extra: String,
    /// the text of the last summary (PostCompact's compact_summary, hooks.md:3532)
    pub last_summary: String,
    /// P3: the chosen folder's CLAUDE.md files and unscoped rules (project_memory.rs), after the user's instructions
    pub project: String,
}

impl Context {
    pub fn new(settings: Arc<Settings>, system_prompt: &str, skills_index: &str, memory: &str, env_tail: &str,
               instructions: &str) -> Self {
        let cto = settings.fixes.claude_tools_only;
        let (system_prompt, env_tail) = if cto { (crate::pytext::cto_text(system_prompt), crate::pytext::cto_text(env_tail)) }
                                        else { (system_prompt.to_string(), env_tail.to_string()) };
        Self { system: system_prompt, skills_index: skills_index.into(), env_tail,
               instructions: instructions.into(),
               memory: memory.into(), messages: vec![], compactions: 0, masked: 0, cleared: 0, thrash: 0,
               clear_warned: false, anchor: None, settings, out_reserve: 0, force_compact: false, aux_usage: (0, 0, 0),
               compact_warned: false, dropped_images: vec![], cmd_hooks: None, events_session: None, summary_extra: String::new(), last_summary: String::new(),
               project: String::new() }
    }

    // ---------------- assembly ----------------
    pub fn system_messages(&self) -> Vec<Value> {
        let mut sys = self.system.clone();
        if !self.skills_index.is_empty() {
            sys += &format!("\n\n{}", self.skills_index);
        }
        let mut out = vec![json!({"role": "system", "content": sys})];
        if !self.instructions.is_empty() {
            out.push(json!({"role": "system", "content": crate::prompts::instructions_block(&self.instructions)}));
        }
        // P3 memory.md:57: project instructions come after the user's own. P0-B instruction-delivery (2026-11-27,
        // CC1-06-57 / SDK-19-81 / APP-51-04): Claude Code sends CLAUDE.md "as a user message after the system prompt",
        // never inside it; measured on Harness-Bench 2026-11-27 (same coding rule: system prompt only 46.0, also as a
        // user note 61.5). normalize_messages merges this note into the first user turn.
        let project_user = !self.project.is_empty();
        // Keep mutable memory index out of the static system prompt when memory_tool or system_rewrite is active
        // so editing /memories/MEMORY.md never invalidates the cross-chat system-prompt KV-cache prefix.
        let memory_user = !self.memory.is_empty() && (self.settings.fixes.memory_tool || self.settings.fixes.system_rewrite);
        if !self.memory.is_empty() && !memory_user {
            let block = crate::prompts::memory_block(&self.memory);
            out.push(json!({"role": "system", "content": block}));
        }
        // 2026-11-16: the per-chat <environment> block (this chat's folder and scratch paths) goes in the conversation
        // as a user-role note, not in the system message. Source: Agent SDK docs (SDK-19-37: environment details
        // "do not affect the system-prompt cache because they are delivered in the conversation"; CC1-30-25: Claude
        // Code sends such context inside a user message). Measured on the VM's vLLM (Flash-Next, hybrid GDN,
        // mamba_cache_mode align, recurrent-checkpoint-policy auto = request_boundaries, which retains only the
        // "leading instructions"): a new chat with the folder inside the system message got 0 cached tokens; with an
        // identical system message and the folder in the user turn it got 23,218 of 23,244 (first token 4.3 s -> 1.8 s).
        // normalize_messages merges this note into the first user turn.
        if !self.env_tail.is_empty() {
            out.push(json!({"role": "user", "content": format!("[Harness note] {}", self.env_tail)}));
        }
        if memory_user {
            let block = if self.settings.fixes.memory_tool {
                crate::prompts::memory_tool_block(&self.memory)
            } else {
                crate::prompts::memory_block(&self.memory)
            };
            out.push(json!({"role": "user", "content": format!("[Harness note] {block}")}));
        }
        if project_user {
            out.push(json!({"role": "user", "content": format!("[Harness note] {}", self.project)}));
        }
        out
    }

    pub fn build(&self, extra_notes: &[String]) -> Vec<Value> {
        let mut msgs = self.system_messages();
        msgs.extend(self.messages.iter().cloned());
        msgs.extend(extra_notes.iter().map(|n| json!({"role": "system", "content": n})));
        msgs
    }

    pub fn total_tokens(&self) -> i64 {
        match self.anchor {
            Some((n, real)) if n <= self.messages.len() => real + self.messages[n..].iter().map(msg_tokens).sum::<i64>(),
            _ => self.estimated_tokens(),
        }
    }

    pub fn estimated_tokens(&self) -> i64 {
        self.system_messages().iter().chain(self.messages.iter()).map(msg_tokens).sum()
    }

    pub fn set_anchor(&mut self, n_messages: usize, prompt_tokens: i64) {
        if prompt_tokens > 0 {
            self.anchor = Some((n_messages, prompt_tokens));
        }
    }

    pub fn drop_anchor(&mut self) {
        self.anchor = None;
    }

    pub fn anchored(&self) -> bool {
        self.anchor.is_some_and(|(n, _)| n <= self.messages.len())
    }

    pub fn anchor_tokens(&self) -> i64 {
        if self.anchored() { self.anchor.map(|a| a.1).unwrap_or(0) } else { 0 }
    }

    /// Replace the whole history (load_state, rewind): the anchor no longer describes it.
    pub fn set_messages(&mut self, messages: Vec<Value>) {
        self.messages = messages;
        self.anchor = None;
    }

    // ---------------- mutation ----------------
    pub fn add_user(&mut self, text: &str) {
        let f = &self.settings.fixes;
        if f.keep_loop_thinking && !f.keep_prior_thinking {
            self.drop_turn_thinking();
        }
        let text = if self.settings.fixes.claude_tools_only { crate::pytext::cto_text(text) } else { text.to_string() };
        self.messages.push(json!({"role": "user", "content": text}));
    }

    /// N (BUILD-01-16): a new user message closes the finished turn, so its thinking is dropped. Returns tokens freed.
    pub fn drop_turn_thinking(&mut self) -> i64 {
        let idx: Vec<usize> = self.messages.iter().enumerate()
            .filter(|(_, m)| role(m) == "assistant" && m.get("reasoning_content").is_some()).map(|(i, _)| i).collect();
        let Some(&first) = idx.first() else { return 0 };
        self.invalidate_from(first);
        let mut saved = 0;
        for i in idx {
            if let Some(r) = self.messages[i].as_object_mut().and_then(|o| o.remove("reasoning_content")) {
                saved += estimate_tokens(r.as_str().unwrap_or(""));
            }
        }
        saved
    }

    pub fn add_assistant(&mut self, content: &str, tool_calls: Option<Vec<Value>>, reasoning: &str) {
        let mut m = Map::new();
        m.insert("role".into(), json!("assistant"));
        m.insert("content".into(), json!(content));
        if let Some(tc) = tool_calls.filter(|t| !t.is_empty()) {
            m.insert("tool_calls".into(), Value::Array(tc));
        }
        if !reasoning.is_empty() {
            // N: the step's thinking goes back whole within the turn; otherwise only 4,000 characters
            let r: String = if self.settings.fixes.keep_loop_thinking { reasoning.into() } else { reasoning.chars().take(4000).collect() };
            m.insert("reasoning_content".into(), json!(r));
        }
        self.messages.push(Value::Object(m));
        self.trim_loop_thinking();
    }

    /// fixes.loop_thinking_keep_last (Qwen3 model card, "No Thinking Content in History"): when the endpoint's protocol
    /// does not need past thinking sent back (llm.reasoning_replay_required: false), the thinking of the current
    /// turn's older assistant steps is dropped, keeping the last N steps'. It goes in one batch once at least
    /// loop_thinking_trim_at_least_tokens would be freed, so the cached prefix is rewritten only every few steps.
    /// Endpoints that need replay (Anthropic signed thinking, DeepSeek / Kimi thinking with tools) keep all of it.
    /// Returns tokens freed.
    pub fn trim_loop_thinking(&mut self) -> i64 {
        let n = self.settings.fixes.loop_thinking_keep_last;
        if n <= 0 || self.settings.llm.reasoning_replay_required {
            return 0;
        }
        let from = self.last_user_index().map(|i| i + 1).unwrap_or(0);
        let idx: Vec<usize> = (from..self.messages.len())
            .filter(|&i| role(&self.messages[i]) == "assistant"
                && self.messages[i].get("reasoning_content").and_then(Value::as_str).is_some_and(|r| !r.is_empty()))
            .collect();
        let old = &idx[..idx.len().saturating_sub(n as usize)];
        let gain: i64 = old.iter().map(|&i| estimate_tokens(self.messages[i]["reasoning_content"].as_str().unwrap_or(""))).sum();
        if old.is_empty() || gain < self.settings.fixes.loop_thinking_trim_at_least_tokens.max(1) {
            return 0;
        }
        let old = old.to_vec();
        self.invalidate_from(old[0]);
        for i in old {
            if let Some(o) = self.messages[i].as_object_mut() {
                o.remove("reasoning_content");
            }
        }
        gain
    }

    pub fn add_tool_result(&mut self, call_id: &str, name: &str, result: &str) {
        // harness-written results only (a note inside them may name a removed tool); what read, bash, grep or a web
        // page returned is the user's own text and stays as it is
        let result = if self.settings.fixes.claude_tools_only && !matches!(name, "read" | "bash" | "grep" | "web_fetch" | "write" | "edit")
            { crate::pytext::cto_text(result) } else { result.to_string() };
        self.messages.push(json!({"role": "tool", "tool_call_id": call_id, "name": name, "content": result}));
    }

    /// Attach tool-returned images directly inside the `role: "tool"` message's multimodal content array so
    /// reasoning models keep their KV cache intact (a synthetic `role: "user"` turn forces chat templates to strip
    /// all prior `reasoning_content`, collapsing prefix cache). Falls back via `move_tool_images_to_user()` if an
    /// upstream provider rejects multimodal `role: "tool"`.
    pub fn add_tool_result_with_images(&mut self, call_id: &str, name: &str, result: &str, images: &[Image]) -> Value {
        if images.is_empty() {
            self.add_tool_result(call_id, name, result);
            return self.messages.last().cloned().unwrap_or(Value::Null);
        }
        let result = if self.settings.fixes.claude_tools_only && !matches!(name, "read" | "bash" | "grep" | "web_fetch" | "write" | "edit")
            { crate::pytext::cto_text(result) } else { result.to_string() };
        let mut parts = vec![json!({"type": "text", "text": result})];
        for (k, im) in images.iter().enumerate() {
            let k = k + 1;
            let label = if im.label.is_empty() { format!("image {k}") } else { im.label.clone() };
            let mime = if im.mime.is_empty() { "image/png" } else { &im.mime };
            let url = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&im.data));
            parts.push(json!({"type": "text", "text": format!("Image {k}: {label}")}));
            parts.push(json!({"type": "image_url", "image_url": {"url": url}, "_label": label,
                              "_tokens": if im.tokens != 0 { im.tokens } else { 1200 }}));
        }
        let m = json!({"role": "tool", "tool_call_id": call_id, "name": name, "content": parts});
        self.messages.push(m.clone());
        m
    }

    /// True if any `role: "tool"` message currently embeds an image part.
    pub fn has_tool_images(&self) -> bool {
        self.messages.iter().any(|m| {
            role(m) == "tool"
                && m.get("content")
                    .and_then(Value::as_array)
                    .is_some_and(|parts| parts.iter().any(is_image_part))
        })
    }

    /// Fallback for strict providers that reject multimodal `role: "tool"` messages: flatten each multimodal tool
    /// message back to plain string content and emit its images in a `role: "user"` message immediately after the
    /// contiguous block of `role: "tool"` responses. Returns the number of image parts moved.
    pub fn move_tool_images_to_user(&mut self) -> usize {
        if !self.has_tool_images() {
            return 0;
        }
        let mut out: Vec<Value> = Vec::with_capacity(self.messages.len() + 2);
        let mut pending_imgs: Vec<(String, Vec<Value>)> = vec![];
        let mut moved = 0usize;
        let flush = |out: &mut Vec<Value>, pending: &mut Vec<(String, Vec<Value>)>| {
            for (tname, mut img_parts) in pending.drain(..) {
                let mut parts = vec![json!({"type": "text", "text": format!("[Images from {tname}]")})];
                parts.append(&mut img_parts);
                out.push(json!({"role": "user", "content": parts}));
            }
        };
        for m in self.messages.drain(..) {
            if role(&m) != "tool" {
                flush(&mut out, &mut pending_imgs);
                out.push(m);
                continue;
            }
            let has_img = m.get("content")
                .and_then(Value::as_array)
                .is_some_and(|parts| parts.iter().any(is_image_part));
            if !has_img {
                out.push(m);
                continue;
            }
            let mut mm = m.clone();
            let tname = mm.get("name").and_then(Value::as_str).unwrap_or("tool").to_string();
            let parts = mm.get("content").and_then(Value::as_array).cloned().unwrap_or_default();
            let mut text_head = String::new();
            let mut img_parts = vec![];
            for (idx, p) in parts.into_iter().enumerate() {
                if idx == 0 && p.get("type").and_then(Value::as_str) == Some("text") {
                    text_head = p.get("text").and_then(Value::as_str).unwrap_or("").to_string();
                } else {
                    if is_image_part(&p) {
                        moved += 1;
                    }
                    img_parts.push(p);
                }
            }
            mm["content"] = json!(text_head);
            out.push(mm);
            if !img_parts.is_empty() {
                pending_imgs.push((tname, img_parts));
            }
        }
        flush(&mut out, &mut pending_imgs);
        self.messages = out;
        if moved > 0 {
            self.anchor = None;
        }
        moved
    }

    /// Keep a harness note in the history where it was sent; a note equal to the message just before is not doubled.
    pub fn add_note(&mut self, note: &str) {
        let reworded;
        let note = if self.settings.fixes.claude_tools_only { reworded = crate::pytext::cto_text(note); reworded.as_str() } else { note };
        if let Some(last) = self.messages.last() {
            if role(last) == "system" && last.get("content").and_then(Value::as_str) == Some(note) {
                return;
            }
        }
        self.messages.push(json!({"role": "system", "content": note}));
    }

    fn last_user_index(&self) -> Option<usize> {
        self.messages.iter().rposition(is_typed_user)
    }

    fn is_note(m: &Value) -> bool {
        role(m) == "system" && !is_summary(m)
    }

    /// Where the kept tail begins: the last `keep_last` messages that are not stored notes, plus the notes among them.
    fn tail_start(&self, keep_last: i64) -> usize {
        let (mut n, mut i) = (0, self.messages.len());
        while i > 0 && n < keep_last {
            i -= 1;
            if !Self::is_note(&self.messages[i]) {
                n += 1;
            }
        }
        i
    }

    /// The images a tool attached, as ONE user message after the tool result, "Image k:" before each.
    pub fn add_images(&mut self, tool_name: &str, images: &[Image]) -> Value {
        let mut parts = vec![json!({"type": "text", "text": format!("[Images from {tool_name}]")})];
        for (k, im) in images.iter().enumerate() {
            let k = k + 1;
            let label = if im.label.is_empty() { format!("image {k}") } else { im.label.clone() };
            let mime = if im.mime.is_empty() { "image/png" } else { &im.mime };
            let url = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&im.data));
            parts.push(json!({"type": "text", "text": format!("Image {k}: {label}")}));
            parts.push(json!({"type": "image_url", "image_url": {"url": url}, "_label": label,
                              "_tokens": if im.tokens != 0 { im.tokens } else { 1200 }}));
        }
        let m = json!({"role": "user", "content": parts});
        self.messages.push(m.clone());
        m
    }

    /// An attached PDF's pages as ONE user message: the header, then per page its label, image and text.
    pub fn add_page_images(&mut self, header: &str, pages: &[PageImage]) -> Value {
        let mut parts = vec![json!({"type": "text", "text": header})];
        for pg in pages {
            let mime = if pg.mime.is_empty() { "image/jpeg" } else { &pg.mime };
            let url = format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&pg.data));
            parts.push(json!({"type": "text", "text": format!("## {}", pg.label)}));
            parts.push(json!({"type": "image_url", "image_url": {"url": url}, "_label": pg.label,
                              "_tokens": if pg.tokens != 0 { pg.tokens } else { 1200 }, "_attached": true}));
            parts.push(json!({"type": "text", "text": pg.text}));
        }
        let m = json!({"role": "user", "content": parts});
        self.messages.push(m.clone());
        m
    }

    /// Keep the newest images; older image parts become a text stub (batch pruning at a high / low mark). Attached
    /// PDF pages go once the chat is ATTACHED_KEEP_MESSAGES messages past them. Returns tokens saved.
    pub fn mask_old_images(&mut self, keep_last: i64, keep_low: Option<i64>) -> i64 {
        let n_msgs = self.messages.len();
        let mut parts: Vec<(usize, usize, bool)> = vec![];
        for (i, m) in self.messages.iter().enumerate() {
            if let Some(Value::Array(c)) = m.get("content") {
                for (j, p) in c.iter().enumerate() {
                    if is_image_part(p) {
                        parts.push((i, j, p.get("_attached").is_some_and(|a| a.as_bool().unwrap_or(!a.is_null()))));
                    }
                }
            }
        }
        let mut old: Vec<(usize, usize)> = parts.iter().filter(|(i, _, a)| *a && n_msgs - i > ATTACHED_KEEP_MESSAGES)
            .map(|(i, j, _)| (*i, *j)).collect();
        let wh: Vec<(usize, usize)> = parts.iter().filter(|(_, _, a)| !*a).map(|(i, j, _)| (*i, *j)).collect();
        if keep_last <= 0 {
            old.extend(wh);
        } else if wh.len() as i64 > keep_last {
            let target = match keep_low { Some(l) if l > 0 => l.min(keep_last), _ => keep_last } as usize;
            old.extend(&wh[..wh.len() - target]);
        }
        if old.is_empty() {
            return 0;
        }
        old.sort();
        self.invalidate_from(old[0].0);
        let mut saved = 0;
        for (i, j) in old {
            let p = &self.messages[i]["content"][j];
            let stub = image_stub(p);
            saved += (int_or(p.get("_tokens"), 1200) - estimate_tokens(stub["text"].as_str().unwrap_or(""))).max(0);
            self.messages[i]["content"][j] = stub;
        }
        saved
    }

    // ---------------- compaction ----------------
    /// Replace every image part with a text note (`{label}` filled in); returns how many were replaced.
    pub fn drop_images(&mut self, note: &str) -> usize {
        let mut n = 0;
        for m in self.messages.iter_mut() {
            if let Some(Value::Array(c)) = m.get_mut("content") {
                if c.iter().any(is_image_part) {
                    for p in c.iter_mut() {
                        if is_image_part(p) {
                            n += 1;
                            *p = json!({"type": "text", "text": pyfmt(note, &[("label", label_of(p).into())])});
                        }
                    }
                }
            }
        }
        if n > 0 {
            self.anchor = None;
        }
        n
    }

    /// Replace older tool outputs with stubs; with min_gain nothing changes until the pass frees that many tokens.
    pub fn mask_old_observations(&mut self, keep_last_turns: i64, min_gain: i64) -> i64 {
        let f = self.settings.fixes.clone();
        let tool_idx: Vec<usize> = self.messages.iter().enumerate().filter(|(_, m)| role(m) == "tool").map(|(i, _)| i).collect();
        let cut = if keep_last_turns > 0 { &tool_idx[..tool_idx.len().saturating_sub(keep_last_turns as usize)] } else { &tool_idx[..] };
        let to_mask: Vec<usize> = cut.iter().copied().filter(|&i| {
            let m = &self.messages[i];
            let c = m.get("content");
            let is_str = matches!(c, None | Some(Value::Null) | Some(Value::String(_)));
            let name = m.get("name").and_then(Value::as_str).unwrap_or("");
            is_str && !PROTECTED_TOOLS.contains(&name) && !text_of(m).starts_with("[tool output masked")
                && estimate_tokens(text_of(m)) > 60
        }).collect();
        let mut a_idx: Vec<usize> = self.messages.iter().enumerate().filter(|(_, m)| role(m) == "assistant").map(|(i, _)| i).collect();
        if f.keep_loop_thinking {
            // N: the current turn's thinking stays, only earlier turns' goes (Python: i < -1 when there is no user)
            let lu = self.last_user_index().map(|x| x as i64).unwrap_or(-1);
            a_idx.retain(|&i| (i as i64) < lu);
            a_idx.push(self.messages.len());
        }
        let mut to_strip: Vec<usize> = a_idx[..a_idx.len().saturating_sub(1)].iter().copied()
            .filter(|&i| self.messages[i].get("reasoning_content").is_some()).collect();
        if f.keep_prior_thinking {
            to_strip.clear();
        }
        if min_gain > 0 {
            let gain: i64 = to_mask.iter().map(|&i| estimate_tokens(text_of(&self.messages[i]))).sum::<i64>()
                + to_strip.iter().map(|&i| estimate_tokens(self.messages[i]["reasoning_content"].as_str().unwrap_or(""))).sum::<i64>();
            if gain < min_gain {
                return 0;
            }
        }
        if let Some(&first) = to_mask.iter().chain(to_strip.iter()).min() {
            self.invalidate_from(first);
        }
        let mut saved = 0;
        for i in to_mask {
            let m = &mut self.messages[i];
            let c = text_of(m).to_string();
            let t = estimate_tokens(&c);
            let s = strip(&c);
            let head: String = if s.is_empty() { String::new() } else { splitlines(s)[0].chars().take(120).collect() };
            let name = m.get("name").and_then(Value::as_str).unwrap_or("tool").to_string();
            m["content"] = json!(format!("[tool output masked: {name}, ~{t} tokens. first line: {head}]"));
            saved += t;
            self.masked += 1;
        }
        for i in to_strip {
            if let Some(r) = self.messages[i].as_object_mut().and_then(|o| o.remove("reasoning_content")) {
                saved += estimate_tokens(r.as_str().unwrap_or(""));
            }
        }
        saved
    }

    /// fixes-v1 E (Anthropic clear_tool_uses): replace the oldest tool results with a placeholder, keeping the last
    /// `clear_keep` and the calls. Returns tokens cleared; 0 when less than clear_at_least_tokens would go.
    pub fn clear_old_tool_results(&mut self) -> i64 {
        let f = self.settings.fixes.clone();
        let tool_idx: Vec<usize> = self.messages.iter().enumerate().filter(|(_, m)| role(m) == "tool").map(|(i, _)| i).collect();
        let cut = if f.clear_keep > 0 { &tool_idx[..tool_idx.len().saturating_sub(f.clear_keep as usize)] } else { &tool_idx[..] };
        let mut todo = vec![];
        for &i in cut {
            let m = &self.messages[i];
            let Some(c) = m.get("content").and_then(Value::as_str) else { continue };
            let name = m.get("name").and_then(Value::as_str).unwrap_or("");
            if c.starts_with("[tool result cleared") || f.clear_exclude_tools.iter().any(|x| x == name) || PROTECTED_TOOLS.contains(&name) {
                continue;
            }
            todo.push((i, estimate_tokens(c)));
        }
        let gain: i64 = todo.iter().map(|x| x.1).sum();
        if todo.is_empty() || gain < f.clear_at_least_tokens.max(1) {
            return 0;
        }
        self.invalidate_from(todo[0].0);
        let rx = Regex::new(r"saved to (/spill/\S+?\.txt)").unwrap();
        let mut saved = 0;
        let n = todo.len() as i64;
        for (i, t) in todo {
            let m = &mut self.messages[i];
            let how = match rx.captures(text_of(m)) {
                Some(c) => pyfmt(py("context.CLEARED_SPILL"), &[("path", c[1].to_string().into())]),
                None => py("context.CLEARED_RERUN").to_string(),
            };
            let name = m.get("name").and_then(Value::as_str).unwrap_or("tool").to_string();
            let ph = pyfmt(py("context.CLEARED_FMT"), &[("name", name.into()), ("tokens", t.into()), ("how", how.into())]);
            saved += (t - estimate_tokens(&ph)).max(0);
            m["content"] = json!(ph);
        }
        self.cleared += n;
        saved
    }

    /// Progressive long-run pruning for large-window models (e.g., 200K-1M): once live context grows
    /// bulky (e.g., >=120K tokens), stub only older *large* tool outputs (>= `min_item_tokens`) outside
    /// the recent `keep_last_turns` window when doing so frees at least `min_total_gain` tokens.
    /// Keeps short reads/outputs and protected tools intact, avoiding frequent KV-cache invalidation
    /// while capping cumulative prompt bloat and attention drift on long sessions.
    pub fn prune_stale_large_outputs(&mut self, keep_last_turns: i64, min_item_tokens: i64, min_total_gain: i64) -> i64 {
        let f = self.settings.fixes.clone();
        let tool_idx: Vec<usize> = self
            .messages
            .iter()
            .enumerate()
            .filter(|(_, m)| role(m) == "tool")
            .map(|(i, _)| i)
            .collect();
        let cut = if keep_last_turns > 0 {
            &tool_idx[..tool_idx.len().saturating_sub(keep_last_turns as usize)]
        } else {
            &tool_idx[..]
        };
        let mut todo: Vec<(usize, i64)> = vec![];
        for &i in cut {
            let m = &self.messages[i];
            let Some(c) = m.get("content").and_then(Value::as_str) else { continue };
            let name = m.get("name").and_then(Value::as_str).unwrap_or("");
            if c.starts_with("[tool output masked")
                || c.starts_with("[tool result cleared")
                || f.clear_exclude_tools.iter().any(|x| x == name)
                || PROTECTED_TOOLS.contains(&name)
            {
                continue;
            }
            let t = estimate_tokens(c);
            if t >= min_item_tokens {
                todo.push((i, t));
            }
        }
        let gain: i64 = todo.iter().map(|x| x.1).sum();
        if todo.is_empty() || gain < min_total_gain.max(1) {
            return 0;
        }
        self.invalidate_from(todo[0].0);
        let mut saved = 0;
        for (i, t) in todo {
            let m = &mut self.messages[i];
            let c = text_of(m).to_string();
            let s = strip(&c);
            let head: String = if s.is_empty() {
                String::new()
            } else {
                splitlines(s)[0].chars().take(120).collect()
            };
            let name = m.get("name").and_then(Value::as_str).unwrap_or("tool").to_string();
            let stub = format!("[tool output masked: {name}, ~{t} tokens. first line: {head}]");
            saved += (t - estimate_tokens(&stub)).max(0);
            m["content"] = json!(stub);
            self.masked += 1;
        }
        saved
    }

    /// messages[i] is about to change: keep the server-counted size of the unchanged prefix before it.
    fn invalidate_from(&mut self, i: usize) {
        if !self.anchored() {
            return;
        }
        let Some((n, real)) = self.anchor else { return };
        if i >= n {
            return;
        }
        let tail: i64 = self.messages[i..n].iter().map(msg_tokens).sum();
        self.anchor = if i == 0 || real - tail <= 0 { None } else { Some((i, real - tail)) };
    }

    pub async fn window(&self, llm: Option<&LlmClient>) -> i64 {
        let b = &self.settings.budget;
        if b.auto_compact_window != 0 {
            return b.auto_compact_window;
        }
        if let Some(l) = llm {
            let w = l.context_window().await;
            if w > 0 {
                return w;
            }
        }
        self.settings.llm.max_model_len
    }

    /// One message as transcript text for the summariser, uncut.
    pub fn render(m: &Value) -> String {
        let r = role(m);
        let mut c = match m.get("content") {
            Some(Value::Array(ps)) => ps.iter().filter(|p| p.is_object()).map(|p| {
                if p.get("type").and_then(Value::as_str) == Some("text") {
                    p.get("text").and_then(Value::as_str).unwrap_or("").to_string()
                } else {
                    format!("[image: {}]", label_of(p))
                }
            }).collect::<Vec<_>>().join(" "),
            Some(Value::String(s)) => s.clone(),
            None | Some(Value::Null) => String::new(),
            Some(v) => py_dumps(v),
        };
        if let Some(Value::Array(tcs)) = m.get("tool_calls").filter(|t| t.as_array().is_some_and(|a| !a.is_empty())) {
            let pyv = |v: Option<&Value>| match v {
                None | Some(Value::Null) => "None".to_string(),
                Some(Value::String(s)) => s.clone(),
                Some(v) => py_dumps(v),
            };
            c += &format!(" {}", tcs.iter().map(|tc| {
                let f = tc.get("function");
                format!("[call {}({})]", pyv(f.and_then(|f| f.get("name"))), pyv(f.and_then(|f| f.get("arguments"))))
            }).collect::<Vec<_>>().join(" "));
        }
        if r == "tool" {
            return format!("tool result ({}): {c}", m.get("name").and_then(Value::as_str).unwrap_or("tool"));
        }
        format!("{r}: {c}")
    }

    /// Pieces of at most ~budget tokens; a longer single message is split too, so every part reaches the summariser.
    pub fn chunks(lines: &[String], budget: i64) -> Vec<String> {
        let (mut out, mut cur, mut acc): (Vec<String>, Vec<String>, i64) = (vec![], vec![], 0);
        for line in lines {
            let t = estimate_tokens(line);
            let chars: Vec<char> = line.chars().collect();
            let pieces: Vec<String> = if t > budget {
                let step = 1000.max((chars.len() as f64 * budget as f64 / t.max(1) as f64) as usize);
                chars.chunks(step).map(|c| c.iter().collect()).collect()
            } else {
                vec![line.clone()]
            };
            for p in pieces {
                let pt = estimate_tokens(&p);
                if !cur.is_empty() && acc + pt > budget {
                    out.push(cur.join("\n"));
                    cur.clear();
                    acc = 0;
                }
                cur.push(p);
                acc += pt;
            }
        }
        if !cur.is_empty() {
            out.push(cur.join("\n"));
        }
        out
    }

    pub async fn summarize(&mut self, llm: &LlmClient, keep_last: i64) -> Result<i64, String> {
        self.summarize_all_users(llm, keep_last).await
    }

    /// PreCompact hooks before a summary (hooks.md:3485-3519): exit 2 or `decision: "block"` skips this compaction
    /// (false); the plain stdout of the others becomes extra instructions for the summary, at most 10,000 characters
    /// per hook. Automatic compaction: trigger "auto", custom_instructions null.
    pub async fn pre_compact(&mut self) -> bool {
        self.pre_compact_as("auto", None).await
    }

    /// PreCompact for either trigger. Source: hooks.md:3504 - for "manual", custom_instructions is what the user passed
    /// to /compact (null when nothing); commands.md:72 and context-window.md:89 - those focus instructions guide the
    /// summary, so they go first in the summary's extra instructions, before the hooks' stdout.
    pub async fn pre_compact_as(&mut self, trigger: &str, instructions: Option<&str>) -> bool {
        self.summary_extra.clear();
        let focus = instructions.map(str::trim).filter(|t| !t.is_empty()).map(String::from);
        let Some(h) = self.cmd_hooks.clone().filter(|h| h.active("PreCompact")) else {
            self.summary_extra = focus.unwrap_or_default();
            return true;
        };
        let mut f = Map::new();
        f.insert("trigger".into(), json!(trigger));
        f.insert("custom_instructions".into(), focus.clone().map(Value::String).unwrap_or(Value::Null));
        let r = h.run("PreCompact", Some(trigger), f).await;
        if r.blocked {
            return false;
        }
        self.summary_extra = focus.into_iter().chain(r.stdout.iter().map(|t| {
            let n = t.chars().count();
            if n > crate::hooks::HOOK_OUTPUT_MAX {
                format!("{}\n[cut at {} characters]", t.chars().take(crate::hooks::HOOK_OUTPUT_MAX).collect::<String>(), crate::hooks::HOOK_OUTPUT_MAX)
            } else {
                t.clone()
            }
        })).collect::<Vec<_>>().join("\n\n");
        true
    }

    /// Claude Code compaction: every typed user message stays verbatim, the last `keep_last` messages stay, the rest is
    /// summarised in chunks. Fix (CX1): the summary is made from tool results and web pages but goes back as a system
    /// message, so it is cleaned like other text that re-enters the context (gates.clean_untrusted: forged harness
    /// markup neutralised, injection warning when the scan matches), as Python already does for MEMORY.md.
    pub async fn summarize_all_users(&mut self, llm: &LlmClient, keep_last: i64) -> Result<i64, String> {
        let mut start = self.tail_start(keep_last);
        while start > 0 && start < self.messages.len() && (role(&self.messages[start]) == "tool" || is_list(&self.messages[start])) {
            start -= 1;
        }
        self.summarize_span(llm, 0, start, true).await
    }

    /// Summarise messages[lo..hi] into one summary note; the messages before and after stay as they are. With
    /// `keep_users` the typed user messages of the range stay verbatim (in front of the note); without, they are part
    /// of the summary (checkpointing.md:37 "Summarize from here": the conversation from that point is compressed).
    /// The range must start and end at a typed user message (or the ends), so no tool call loses its result.
    pub async fn summarize_span(&mut self, llm: &LlmClient, lo: usize, hi: usize, keep_users: bool) -> Result<i64, String> {
        let hi = hi.min(self.messages.len());
        let lo = lo.min(hi);
        if let Some(sid) = &self.events_session {
            // W039-20, SDK-30-291: the UI is told before the summary call starts, not only after it
            let mut d = serde_json::Map::new();
            d.insert("messages".into(), json!(hi - lo));
            crate::events::bus().emit(sid, "compaction_started", d);
        }
        let head: Vec<Value> = self.messages[..lo].to_vec();
        let (older, tail) = (&self.messages[lo..hi], &self.messages[hi..]);
        let users: Vec<Value> = if keep_users { older.iter().filter(|m| is_typed_user(m)).cloned().collect() } else { vec![] };
        let middle: Vec<&Value> = older.iter().filter(|m| !keep_users || !is_typed_user(m)).collect();
        if middle.is_empty() {
            return Ok(0);
        }
        let fx = self.settings.fixes.budget_context_fixes;
        let mut tail = tail.to_vec();
        let mut users = users;
        let before = self.estimated_tokens();
        let budget = 4000.max((self.window(Some(llm)).await / 4).min(100_000));
        let parts = Self::chunks(&middle.iter().map(|m| Self::render(m)).collect::<Vec<_>>(), budget);
        let mut summary = String::new();
        let n = parts.len();
        for (k, part) in parts.iter().enumerate() {
            let text = format!("{}Conversation part {} of {n} (the user's messages are kept separately, verbatim):\n{part}",
                               if summary.is_empty() { String::new() } else { format!("Summary so far:\n{summary}\n\n") }, k + 1);
            // A13 (compaction on demand, "when no summary comes back": a summary exists only if the call ended
            // normally with text; on a max_tokens cut resend with a larger cap): one retry with twice the cap
            let mut cap = AUTO_SUMMARY_TOKENS;
            let tries = if fx { 2 } else { 1 };
            for attempt in 0..tries {
                let o = RequestOpts { enable_thinking: Some(false), max_tokens: Some(cap),
                                      reasoning_effort: Some("low".into()), ..Default::default() };
                let mut sys = crate::pytext::py_fx("prompts.SUMMARIZER_AUTO_SYSTEM", fx).to_string();
                if !self.summary_extra.is_empty() {
                    // Source: hooks.md:3519 - PreCompact stdout: instructions for the compaction summary
                    sys = format!("{sys}\n\nAdditional instructions for this summary:\n{}", self.summary_extra);
                }
                let res = llm.chat(&[json!({"role": "system", "content": sys}),
                                     json!({"role": "user", "content": text.clone()})], &o).await.map_err(|e| e.0)?;
                self.aux_usage.0 += res.prompt_tokens;
                self.aux_usage.1 += res.completion_tokens;
                self.aux_usage.2 += res.cached_tokens.unwrap_or(0).max(0).min(res.prompt_tokens);
                let s = strip(&res.content);
                let complete = !fx || res.finish_reason != "length";
                if !s.is_empty() && (complete || attempt + 1 == tries) {
                    summary = s.to_string();
                    break;
                }
                cap *= 2;
            }
        }
        if summary.is_empty() {
            if fx {
                // A13: no summary -> the history is not replaced (the caller falls back to its emergency path)
                return Err("the summarizer returned no summary (twice); history kept".into());
            }
            summary = "(summary unavailable)".into();
        }
        let mut restate: Vec<String> = vec![];
        if fx {
            // A14 (Claude Code changelog: compaction kept too much dense text such as base64 or SVG): the user's
            // messages stay verbatim, but dense blobs inside them are replaced by a stub
            for u in users.iter_mut() {
                let t2 = u.get("content").and_then(Value::as_str).map(strip_dense);
                if let Some(t2) = t2 {
                    if t2.len() != text_of(u).len() {
                        u["content"] = json!(t2);
                    }
                }
            }
            // A17 (compaction on demand, "how it fits": instructions in the summarized range are gone; restate
            // them): the latest denial / scan notes that fell into the summarized part go back verbatim
            for pfx in STANDING_NOTE_PREFIXES {
                if let Some(m) = middle.iter().rev().find(|m| role(m) == "system" && text_of(m).starts_with(pfx)) {
                    restate.push(text_of(m).to_string());
                }
            }
            // A18 (same section: images and documents in the range are gone): remember which, for COMPACTED_NOTE
            self.dropped_images = middle.iter().filter_map(|m| m.get("content").and_then(Value::as_array))
                .flat_map(|ps| ps.iter().filter(|p| is_image_part(p)).map(label_of).collect::<Vec<_>>()).collect();
            // A21 (preserved thinking, "custom compaction on the client"): earlier turns' thinking in the kept tail
            // goes; the loop in progress (after the last typed user message) keeps its own
            if let Some(lu) = tail.iter().rposition(is_typed_user) {
                for m in tail[..lu].iter_mut() {
                    if let Some(o) = m.as_object_mut() {
                        o.remove("reasoning_content");
                    }
                }
            }
        }
        let g = &self.settings.gates;
        let summary = crate::gates::clean_untrusted(&summary, "conversation summary", g.injection_scan_enabled);
        self.last_summary = summary.clone();
        let scope = if keep_users {
            "(The user's messages above are kept verbatim; this summary covers the work done since the conversation began, in order.)"
        } else {
            "(This summary covers the conversation from this point on, the user's messages included, in order.)"
        };
        let note = format!("{}\n{scope}\n{summary}", py("context.SUMMARY_PREFIX"));
        let mut msgs = head;
        msgs.extend(users);
        msgs.push(json!({"role": "system", "content": note}));
        msgs.extend(restate.into_iter().map(|t| json!({"role": "system", "content": t})));
        msgs.extend(tail);
        self.messages = msgs;
        self.drop_anchor();
        self.compactions += 1;
        Ok(before - self.estimated_tokens())
    }

    /// Effective threshold for `clear_old_tool_results`:
    /// - `> 0`: fixed token threshold (backward-compatible explicit config)
    /// - `0`: disabled
    /// - `< 0`: auto-scale to 75% of the model's `auto_compact` trigger so large-window models (200K-1M)
    ///   never suffer premature KV-cache wipes while small-window models still clear before compaction.
    fn clear_trigger(&self, compact_trigger: i64) -> i64 {
        let cfg = self.settings.budget.clear_tool_results_after_tokens;
        if cfg < 0 {
            (compact_trigger * 3) / 4
        } else {
            cfg
        }
    }

    fn auto_clear(&mut self, info: &mut Map<String, Value>, before: i64, compact_trigger: i64) -> i64 {
        let trig = self.clear_trigger(compact_trigger);
        if !(self.settings.fixes.clear_tool_results && trig > 0 && before >= trig) {
            return before;
        }
        let freed = self.clear_old_tool_results();
        if freed != 0 {
            info.insert("cleared".into(), json!(freed));
            info.insert("tokens_before_clear".into(), json!(before));
            let b = self.total_tokens();
            info.insert("tokens_before".into(), json!(b));
            return b;
        }
        before
    }

    /// O (BUILD-08-15): near the clearing point the model is told once; re-armed by every clear.
    fn clear_warning(&mut self, info: &mut Map<String, Value>, tokens: i64, compact_trigger: i64) {
        let f = &self.settings.fixes;
        let trig = self.clear_trigger(compact_trigger);
        if !(f.clear_warning && f.clear_tool_results && trig > 0) {
            return;
        }
        if info.get("cleared").is_some_and(|v| v.as_i64().unwrap_or(1) != 0) {
            self.clear_warned = false;
        } else if !self.clear_warned && tokens as f64 >= f.clear_warning_frac * trig as f64 {
            self.clear_warned = true;
            info.insert("clear_warning".into(), json!(true));
        }
    }

    async fn enforce_auto(&mut self, llm: Option<&LlmClient>, mut info: Map<String, Value>)
                          -> Result<Map<String, Value>, CompactionThrashing> {
        let win = self.window(llm).await;
        let fx = self.settings.fixes.budget_context_fixes;
        // A12 (compaction on demand: compact before you outgrow it): the reserve is at least one step's output cap +
        // margin, so no step starts with less room than its max_tokens
        let reserve = if fx { self.settings.budget.auto_compact_reserve_tokens.max(self.out_reserve) } else {
            self.settings.budget.auto_compact_reserve_tokens
        };
        let trigger = (win / 2).max(win - reserve);
        info.insert("trigger".into(), json!(trigger));
        let tb = info["tokens_before"].as_i64().unwrap_or(0);
        let mut before = self.auto_clear(&mut info, tb, trigger);
        // On large-window models (>=200K) where clear_trigger is far above 120K, progressively prune
        // only bulky stale tool outputs (>=1.5K tokens each, >=15K total gain) once live context
        // reaches 120K tokens so long runs do not suffer attention drift or unbounded prompt burn.
        const STALE_PRUNE_THRESHOLD: i64 = 120_000;
        if before >= STALE_PRUNE_THRESHOLD && before < self.clear_trigger(trigger) {
            let keep = self.settings.budget.keep_last_turns_unmasked.max(4);
            let pruned = self.prune_stale_large_outputs(keep, 1_500, 15_000);
            if pruned > 0 {
                info.insert("stale_pruned".into(), json!(pruned));
                before = self.total_tokens();
                info.insert("tokens_before".into(), json!(before));
            }
        }
        self.clear_warning(&mut info, before, trigger);
        let forced = fx && std::mem::take(&mut self.force_compact);
        if forced {
            info.insert("forced".into(), json!(true));
        }
        // A15 (context editing + memory tool; prompting best practices "save state before the refresh"): one notice
        // shortly before the compaction, re-armed by it
        if fx && self.settings.fixes.clear_warning && !forced && !self.compact_warned && before < trigger
            && before as f64 >= self.settings.fixes.clear_warning_frac * trigger as f64 {
            self.compact_warned = true;
            info.insert("compact_warning".into(), json!(true));
        }
        let gated = match llm.filter(|_| before >= trigger || forced) {
            Some(l) if !self.pre_compact().await => {
                // Source: hooks.md:3493 - a blocked proactive compaction is skipped; the conversation goes on uncompacted
                info.insert("compact_blocked".into(), json!(true));
                let _ = l;
                None
            }
            x => x,
        };
        if let Some(l) = gated {
            self.compact_warned = false;
            let n = self.compactions;
            match self.summarize_all_users(l, self.settings.budget.keep_last_turns_unmasked).await {
                Ok(_) => {
                    info.insert("summarized".into(), json!(self.compactions > n));
                }
                Err(e) => {
                    info.insert("summary_error".into(), json!(e));
                    self.mask_old_observations(2, 0); // emergency, as on the older path
                }
            }
            let freed = before - self.total_tokens();
            info.insert("freed".into(), json!(freed));
            self.thrash = if (freed as f64) < THRASH_MIN_FRAC * win as f64 { self.thrash + 1 } else { 0 };
            if self.thrash >= THRASH_ROW {
                return Err(CompactionThrashing(format!(
                    "auto-compaction freed less than {}% of the {win}-token window {THRASH_ROW} times in a row (context ~{} \
                     tokens); stopped instead of compacting again. Start a new chat, or split the request into smaller parts.",
                    (THRASH_MIN_FRAC * 100.0) as i64, self.total_tokens())));
            }
        }
        info.insert("tokens_after".into(), json!(self.total_tokens()));
        Ok(info)
    }

    /// Last-resort context: the user's messages + the latest summary + the last assistant/tool pair.
    /// STAB-06: Collect kept indices in a `BTreeSet<usize>` and emit strictly in original chronological order,
    /// ensuring no orphaned `role: "tool"` message appears without its owning `assistant` tool_calls message.
    pub fn minimal(&mut self) {
        let len = self.messages.len();
        if len == 0 {
            return;
        }
        let mut kept: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
        let users: Vec<usize> = self.messages.iter().enumerate().filter(|(_, m)| is_typed_user(m)).map(|(i, _)| i).collect();
        if users.is_empty() {
            kept.insert(0);
        } else {
            kept.extend(users);
        }
        if let Some(summ_i) = (1..len).rfind(|&i| is_summary(&self.messages[i])) {
            kept.insert(summ_i);
        }
        let mut start = if len > 3 { self.tail_start(2).max(1) } else { 1 };
        while start > 1 && start < len && (role(&self.messages[start]) == "tool" || is_list(&self.messages[start])) {
            start -= 1;
        }
        for i in start..len {
            kept.insert(i);
        }
        // Guarantee no orphaned `role: "tool"` messages: if a tool message is kept, include its owning assistant
        // message (walking back past contiguous tool messages), or drop the tool message if none exists.
        let snapshot: Vec<usize> = kept.iter().copied().collect();
        for i in snapshot {
            if role(&self.messages[i]) == "tool" {
                let mut j = i;
                let mut found_assistant = false;
                while j > 0 {
                    j -= 1;
                    let r = role(&self.messages[j]);
                    if r == "assistant" {
                        if self.messages[j].get("tool_calls").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
                            kept.insert(j);
                            found_assistant = true;
                        }
                        break;
                    } else if r != "tool" {
                        break;
                    }
                }
                if !found_assistant {
                    kept.remove(&i);
                }
            }
        }
        let dropped = len.saturating_sub(kept.len());
        let mut out: Vec<Value> = Vec::with_capacity(kept.len() + 1);
        let mut note_inserted = false;
        let mut prev_idx: Option<usize> = None;
        for i in kept {
            if !note_inserted && self.settings.fixes.budget_context_fixes && dropped > 0 {
                if let Some(p) = prev_idx {
                    if i > p + 1 {
                        // A19 (Claude Code changelog: tell Claude when compaction had to leave the oldest messages out)
                        out.push(json!({"role": "system", "content": dropped_note(dropped)}));
                        note_inserted = true;
                    }
                }
            }
            out.push(self.messages[i].clone());
            prev_idx = Some(i);
        }
        if !note_inserted && self.settings.fixes.budget_context_fixes && dropped > 0 {
            out.push(json!({"role": "system", "content": dropped_note(dropped)}));
        }
        self.messages = out;
        self.drop_anchor();
        self.mask_old_observations(1, 0);
    }

    pub async fn enforce(&mut self, llm: Option<&LlmClient>) -> Result<Map<String, Value>, CompactionThrashing> {
        let b = self.settings.budget.clone();
        let mut info = Map::new();
        info.insert("tokens_before".into(), json!(self.total_tokens()));
        info.insert("masked".into(), json!(0));
        info.insert("summarized".into(), json!(false));
        if b.auto_compact {
            return self.enforce_auto(llm, info).await;
        }
        // Scale static non-auto thresholds proportionally on large-window (>128K) models only when left at
        // legacy 60K/85K/100K defaults so explicit user/test caps are respected verbatim.
        let win = self.window(llm).await;
        let is_legacy_defaults = b.mask_observations_after_tokens == 60_000
            && b.summarize_after_tokens == 85_000
            && b.hard_context_limit_tokens == 100_000;
        let (mask_after, summarize_after, hard_limit) = if win > 128_000 && is_legacy_defaults {
            let hard = (win - self.settings.budget.auto_compact_reserve_tokens.max(self.out_reserve)).max(b.hard_context_limit_tokens);
            ((hard * 6) / 10, (hard * 85) / 100, hard)
        } else {
            (b.mask_observations_after_tokens, b.summarize_after_tokens, b.hard_context_limit_tokens)
        };
        if info["tokens_before"].as_i64().unwrap_or(0) > mask_after {
            let m = self.mask_old_observations(b.keep_last_turns_unmasked, mask_after.div_euclid(20));
            info.insert("masked".into(), json!(m));
        }
        if self.total_tokens() > summarize_after && self.settings.fixes.clear_tool_results {
            let c = self.clear_old_tool_results();
            info.insert("cleared".into(), json!(c));
        }
        let over = self.total_tokens() > summarize_after;
        let gated = match llm.filter(|_| over) {
            Some(_) if !self.pre_compact().await => {
                info.insert("compact_blocked".into(), json!(true));
                None
            }
            x => x,
        };
        if let Some(l) = gated {
            match self.summarize(l, 6).await {
                Ok(_) => {
                    info.insert("summarized".into(), json!(true));
                }
                Err(e) => {
                    info.insert("summary_error".into(), json!(e));
                    self.mask_old_observations(2, 0);
                }
            }
        }
        let mut hard_dropped = 0usize;
        // hard limit: drop the oldest steps (an assistant turn with its results and images) until under the cliff;
        // summaries and the user's own messages are kept
        while self.total_tokens() > hard_limit && self.messages.len() > 3 {
            let len = self.messages.len();
            let mut i = 1;
            while i < len - 2 && (is_summary(&self.messages[i]) || is_typed_user(&self.messages[i])) {
                i += 1;
            }
            if i >= len - 2 {
                break;
            }
            let mut j = i + 1;
            while j < len && (role(&self.messages[j]) == "tool" || is_list(&self.messages[j])) {
                j += 1;
            }
            if j > len - 2 && j > i + 1 {
                break;
            }
            self.messages.drain(i..j);
            self.drop_anchor();
            hard_dropped += j - i;
        }
        if self.settings.fixes.budget_context_fixes && hard_dropped > 0 {
            // A19: one note where the dropped steps were
            let at = self.messages.iter().rposition(|m| is_summary(m) || is_typed_user(m)).map(|k| k + 1).unwrap_or(0)
                .min(self.messages.len().saturating_sub(2));
            self.messages.insert(at, json!({"role": "system", "content": dropped_note(hard_dropped)}));
            self.drop_anchor();
            info.insert("dropped".into(), json!(hard_dropped));
        }
        info.insert("tokens_after".into(), json!(self.total_tokens()));
        Ok(info)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bcf;
#[cfg(test)]
mod tests_p4;

#[cfg(test)]
mod audit_tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn minimal_preserves_order_and_no_orphaned_tool_stab_06() {
        let mut ctx = Context::new(Arc::new(Settings::default()), "sys", "", "", "", "");
        ctx.messages = vec![
            json!({"role": "user", "content": "turn 1"}),
            json!({"role": "assistant", "content": "a1"}),
            json!({"role": "system", "content": "[summary] earlier summary"}),
            json!({"role": "user", "content": "turn 2"}),
            json!({"role": "assistant", "content": "", "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "read", "arguments": "{}"}}]}),
            json!({"role": "tool", "tool_call_id": "c1", "name": "read", "content": "ok"}),
            json!({"role": "assistant", "content": "done"}),
        ];
        ctx.minimal();
        let contents: Vec<String> = ctx.messages.iter().map(|m| m["content"].as_str().unwrap_or("").to_string()).collect();
        let i_t1 = contents.iter().position(|c| c == "turn 1").unwrap();
        let i_t2 = contents.iter().position(|c| c == "turn 2").unwrap();
        let i_done = contents.iter().position(|c| c == "done").unwrap();
        assert!(i_t1 < i_t2 && i_t2 < i_done, "chronological order must be preserved: {contents:?}");
        // Verify no orphaned role:"tool" message exists
        for (i, m) in ctx.messages.iter().enumerate() {
            if role(m) == "tool" {
                assert!(i > 0 && (role(&ctx.messages[i - 1]) == "assistant" || role(&ctx.messages[i - 1]) == "tool"));
            }
        }
    }

    #[test]
    fn negative_clear_threshold_scales_with_model_compact_trigger() {
        let mut s = Settings::default();
        s.budget.clear_tool_results_after_tokens = -1;
        let ctx = Context::new(Arc::new(s), "sys", "", "", "", "");
        assert_eq!(ctx.clear_trigger(32_768), 24_576, "64K local VM window scales down cleanly");
        assert_eq!(ctx.clear_trigger(167_000), 125_250, "200K model avoids premature 45K cache wipe");
        assert_eq!(ctx.clear_trigger(931_904), 698_928, "1M model scales to 75% of trigger");
        // Positive and zero thresholds remain unchanged
        let mut s_pos = Settings::default();
        s_pos.budget.clear_tool_results_after_tokens = 1_000;
        let ctx_pos = Context::new(Arc::new(s_pos), "sys", "", "", "", "");
        assert_eq!(ctx_pos.clear_trigger(167_000), 1_000);
        let mut s_zero = Settings::default();
        s_zero.budget.clear_tool_results_after_tokens = 0;
        let ctx_zero = Context::new(Arc::new(s_zero), "sys", "", "", "", "");
        assert_eq!(ctx_zero.clear_trigger(167_000), 0);
    }

    #[test]
    fn tool_images_stay_in_tool_role_and_fallback_cleanly() {
        let mut ctx = Context::new(Arc::new(Settings::default()), "sys", "", "", "", "");
        ctx.add_user("inspect img.png");
        ctx.add_assistant("", Some(vec![
            json!({"id": "c1", "type": "function", "function": {"name": "read", "arguments": "{\"path\":\"img.png\"}"}}),
            json!({"id": "c2", "type": "function", "function": {"name": "read", "arguments": "{\"path\":\"a.txt\"}"}}),
        ]), "thinking before tool call");
        let img = Image { mime: "image/png".into(), data: vec![1, 2, 3, 4], label: "img.png".into(), tokens: 1200 };
        ctx.add_tool_result_with_images("c1", "read", "[image attached]", &[img]);
        ctx.add_tool_result("c2", "read", "hello");
        // No synthetic user turn was added after the tool results (preserves KV cache).
        assert_eq!(ctx.messages.iter().filter(|m| role(m) == "user").count(), 1);
        assert!(ctx.has_tool_images());
        // normalize_messages preserves the multimodal role:"tool" array and strips private keys.
        let norm = crate::llm::normalize_messages(&ctx.build(&[]));
        let t1 = norm.iter().find(|m| m.get("tool_call_id").and_then(Value::as_str) == Some("c1")).unwrap();
        let parts = t1["content"].as_array().unwrap();
        assert!(parts.iter().any(|p| p["type"] == "image_url" && p.get("_label").is_none()));
        // Fallback moves images into a role:"user" message placed AFTER the contiguous role:"tool" block.
        let moved = ctx.move_tool_images_to_user();
        assert_eq!(moved, 1);
        assert!(!ctx.has_tool_images());
        assert_eq!(ctx.messages.len(), 5);
        assert_eq!(role(&ctx.messages[2]), "tool");
        assert_eq!(ctx.messages[2]["content"].as_str(), Some("[image attached]"));
        assert_eq!(role(&ctx.messages[3]), "tool");
        assert_eq!(role(&ctx.messages[4]), "user");
        assert!(ctx.messages[4]["content"].as_array().unwrap().iter().any(is_image_part));
    }

    #[test]
    fn mask_old_images_works_on_tool_role_images() {
        let mut ctx = Context::new(Arc::new(Settings::default()), "sys", "", "", "", "");
        let img1 = Image { mime: "image/png".into(), data: vec![1, 2], label: "p1.png".into(), tokens: 1200 };
        let img2 = Image { mime: "image/png".into(), data: vec![3, 4], label: "p2.png".into(), tokens: 1200 };
        ctx.add_tool_result_with_images("c1", "read", "page 1", &[img1]);
        ctx.add_tool_result_with_images("c2", "read", "page 2", &[img2]);
        let saved = ctx.mask_old_images(1, Some(1));
        assert!(saved > 0);
        // First tool message image was stubbed; second still has its image_url.
        assert!(!ctx.messages[0]["content"].as_array().unwrap().iter().any(is_image_part));
        assert!(ctx.messages[1]["content"].as_array().unwrap().iter().any(is_image_part));
    }

    #[test]
    fn prune_stale_large_outputs_only_stubs_bulky_older_outputs() {
        let mut ctx = Context::new(Arc::new(Settings::default()), "sys", "", "", "", "");
        let bulky = format!("build log header\n{}", "x".repeat(12_000)); // ~3,000 tokens
        ctx.add_tool_result("c1", "bash", &bulky);
        ctx.add_tool_result("c2", "read", "short file contents");
        ctx.add_tool_result("c3", "bash", &bulky);
        ctx.add_tool_result("c4", "bash", &bulky); // recent (protected by keep_last_turns=2)
        ctx.add_tool_result("c5", "bash", &bulky); // recent (protected by keep_last_turns=2)

        // Gain threshold too high -> no-op
        assert_eq!(ctx.prune_stale_large_outputs(2, 1_500, 100_000), 0);
        // Realistic threshold -> stubs c1 & c3, preserves short c2 and recent c4/c5
        let saved = ctx.prune_stale_large_outputs(2, 1_500, 3_000);
        assert!(saved > 3_000, "expected bulky stale logs to be pruned, saved={saved}");
        assert!(text_of(&ctx.messages[0]).starts_with("[tool output masked: bash,"));
        assert_eq!(text_of(&ctx.messages[1]), "short file contents");
        assert!(text_of(&ctx.messages[2]).starts_with("[tool output masked: bash,"));
        assert_eq!(text_of(&ctx.messages[3]), bulky);
        assert_eq!(text_of(&ctx.messages[4]), bulky);
    }
}
