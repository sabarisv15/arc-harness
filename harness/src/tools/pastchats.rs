//! R2 (2026-11-28): past-chat search, as in the Claude apps (Claude Help Center "Search and reference past chats",
//! docs/reference/anthropic-raw/inv/raw/APP/ha-11817273.txt:5-22, 44-61, 96-97). Two model tools over this user's own
//! saved harness chats:
//!  - `conversation_search` (query -> matching snippets of earlier chats; ha-11817273:7-15 "ask Claude about your
//!    previous conversations naturally", shown in the chat as a tool call)
//!  - `recent_chats` (the latest n chats, optionally before / after a time; ha-11817273:12-14 "continue where we left off")
//!
//! What is searched: the chats of the same user only; never the current chat; never a chat started incognito
//! (ha-11817273:21-22: "Claude won't pull information from incognito chats"); inside a project only that project's
//! chats, outside projects only chats outside projects (ha-11817273:8-10). The session metadata file
//! `<trajectories_dir>/<session>.meta.json` records incognito / project for that.
//! Each hit: chat_id (the bridge's thread id: the session id without its last "-g<digits>"), title (the first user
//! message, trimmed), date, snippet. Snippets are scanned like any other untrusted text before the model sees them
//! (gates::clean_untrusted), and the hits are sent as a `past_chats` event so the UI can show citations back to the
//! chats (ha-11817273:96-97).

use super::{arg_i64, arg_str, Tool, ToolContext, ToolFuture};
use crate::config::Settings;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// Who is searching and from where (set by the API per message; None = the tools refuse).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PastChatScope {
    pub user: String,
    /// the current chat's id (its sessions are never returned)
    pub chat_id: String,
    /// the project the current chat is in (R10 body memory_scope "project:<id>"), None = outside projects
    pub project: Option<String>,
}

pub const MAX_RESULTS: usize = 10;
pub const MAX_RECENT: usize = 20;
/// the newest chats read per search (a local laptop history; a bound on the work per call)
pub const SCAN_LIMIT: usize = 400;
const SNIPPET_CHARS: usize = 320;

/// The bridge's thread id: session ids are "<thread_id>-g<gen>"; anything else is its own chat.
pub fn chat_id(sid: &str) -> String {
    if let Some(i) = sid.rfind("-g") {
        let tail = &sid[i + 2..];
        if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) && i > 0 {
            return sid[..i].to_string();
        }
    }
    sid.to_string()
}

fn meta_path(s: &Settings, sid: &str) -> PathBuf {
    Path::new(&s.paths.trajectories_dir).join(format!("{sid}.meta.json"))
}

/// The session's metadata ({} when none was written).
pub fn read_meta(s: &Settings, sid: &str) -> Map<String, Value> {
    std::fs::read_to_string(meta_path(s, sid)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// Record incognito / project for a session. Incognito is sticky: once a chat was incognito it stays out of searches.
pub fn write_meta(s: &Settings, sid: &str, incognito: bool, project: Option<&str>) {
    let mut m = read_meta(s, sid);
    let was = m.get("incognito").and_then(Value::as_bool).unwrap_or(false);
    let before = m.clone();
    m.insert("incognito".into(), json!(was || incognito));
    if !m.contains_key("project") {
        m.insert("project".into(), project.map(|p| json!(p)).unwrap_or(Value::Null));
    }
    if m != before {
        let _ = std::fs::create_dir_all(&s.paths.trajectories_dir);
        let _ = std::fs::write(meta_path(s, sid), serde_json::to_string(&Value::Object(m)).unwrap_or_default());
    }
}

pub fn is_incognito(s: &Settings, sid: &str) -> bool {
    read_meta(s, sid).get("incognito").and_then(Value::as_bool).unwrap_or(false)
}

fn is_subagent(sid: &str) -> bool {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"-sub[a-z]{1,3}\d+$").unwrap()).is_match(sid)
}

fn owner(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines().take(5).filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|r| r.get("kind").and_then(Value::as_str) == Some("session_start"))
        .and_then(|r| r.get("user").and_then(Value::as_str).map(String::from))
}

fn content_text(c: &Value) -> String {
    match c {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// One earlier chat as the tools see it.
#[derive(Debug, Clone)]
pub struct PastChat {
    pub session_id: String,
    pub chat_id: String,
    pub title: String,
    pub mtime: i64,
    /// (role, text) of the user's messages (typed text only) and the answers
    pub turns: Vec<(String, String)>,
}

fn load_chat(s: &Settings, sid: &str, mtime: i64) -> Option<PastChat> {
    let p = Path::new(&s.paths.trajectories_dir).join(format!("{sid}.state.json"));
    let d: Value = serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
    let mut turns = vec![];
    for m in d.get("messages").and_then(Value::as_array).into_iter().flatten() {
        let role = m.get("role").and_then(Value::as_str).unwrap_or("");
        let text = content_text(m.get("content").unwrap_or(&Value::Null));
        match role {
            "user" if !text.starts_with("[Harness note]") && !text.trim().is_empty() => {
                turns.push(("user".to_string(), crate::api::strip_harness_parts(&text).trim().to_string()))
            }
            "assistant" if !text.trim().is_empty() => turns.push(("assistant".to_string(), text.trim().to_string())),
            _ => {}
        }
    }
    let first_typed = d.get("user_texts").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str).map(String::from)
        .or_else(|| turns.iter().find(|(r, _)| r == "user").map(|(_, t)| t.clone())).unwrap_or_default();
    // the stored first message carries the harness's per-message notes ("[Today's date: ...]"): the title is the typed text
    let first_typed = crate::api::strip_harness_parts(&first_typed).trim().to_string();
    let one_line: String = first_typed.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = if one_line.chars().count() > 80 { format!("{}…", one_line.chars().take(80).collect::<String>()) } else { one_line };
    Some(PastChat { session_id: sid.to_string(), chat_id: chat_id(sid), title, mtime, turns })
}

/// The user's earlier chats in scope, newest first, one per chat id (its newest session, with the turns of its older
/// sessions added).
pub fn chats_in_scope(s: &Settings, scope: &PastChatScope) -> Vec<PastChat> {
    let mut out: Vec<PastChat> = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for p in crate::trajectory::Trajectory::list_sessions(None, s).into_iter().take(SCAN_LIMIT * 3) {
        if out.len() >= SCAN_LIMIT {
            break;
        }
        let sid = p.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        if sid.is_empty() || is_subagent(&sid) {
            continue;
        }
        let cid = chat_id(&sid);
        if cid == scope.chat_id {
            continue;
        }
        let meta = read_meta(s, &sid);
        if meta.get("incognito").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let proj = meta.get("project").and_then(Value::as_str).map(String::from);
        if proj != scope.project {
            continue;
        }
        if owner(&p).as_deref() != Some(scope.user.as_str()) {
            continue;
        }
        // 2026-11-28 (tested on the bridge): an edited question starts a new session (-g1) and the bridge keeps the old
        // branch, so the chat's older sessions are searched too: their turns join the newest one (one row per chat)
        if seen.contains(&cid) {
            let mtime = 0;
            if let Some(old) = load_chat(s, &sid, mtime) {
                if let Some(c) = out.iter_mut().find(|c| c.chat_id == cid) {
                    c.turns.extend(old.turns);
                }
            }
            continue;
        }
        let mtime = p.metadata().ok().and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        if let Some(c) = load_chat(s, &sid, mtime) {
            if c.turns.is_empty() {
                continue;
            }
            seen.insert(cid);
            out.push(c);
        }
    }
    out
}

/// Query words: split on white space and ASCII punctuation (Tamil letters with their vowel signs stay whole), at least
/// two characters, lower case.
pub fn query_terms(q: &str) -> Vec<String> {
    let mut v: Vec<String> = q.split(|c: char| c.is_whitespace() || (c.is_ascii_punctuation() && c != '-' && c != '_'))
        .map(|w| w.trim_matches(|c: char| c == '-' || c == '_').to_lowercase()).filter(|w| w.chars().count() >= 2).collect();
    v.dedup();
    v
}

fn snippet(text: &str, at_byte: usize) -> String {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let pos = chars.iter().position(|(b, _)| *b >= at_byte).unwrap_or(0);
    let start = pos.saturating_sub(SNIPPET_CHARS / 3);
    let end = (start + SNIPPET_CHARS).min(chars.len());
    let mut s: String = chars[start..end].iter().map(|(_, c)| *c).collect();
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{}{s}{}", if start > 0 { "…" } else { "" }, if end < chars.len() { "…" } else { "" })
}

/// Score each chat against the query: every term found adds its count (at most 5 per term), the whole phrase adds 5.
/// Returns (score, chat, snippet), best first; ties go to the newer chat.
pub fn rank(chats: Vec<PastChat>, query: &str, limit: usize) -> Vec<(i64, PastChat, String)> {
    let terms = query_terms(query);
    let phrase = query.trim().to_lowercase();
    if terms.is_empty() && phrase.chars().count() < 2 {
        return vec![];
    }
    let mut hits = vec![];
    for c in chats {
        let mut total = 0i64;
        let (mut best, mut best_snip) = (0i64, String::new());
        let title_l = c.title.to_lowercase();
        for (role, text) in c.turns.iter() {
            let low = text.to_lowercase();
            let mut sc = 0i64;
            let mut first: Option<usize> = None;
            for t in &terms {
                let n = low.matches(t.as_str()).count().min(5) as i64;
                if n > 0 {
                    sc += n;
                    let at = low.find(t.as_str()).unwrap_or(0);
                    first = Some(first.map_or(at, |f| f.min(at)));
                }
            }
            if phrase.chars().count() >= 2 && low.contains(&phrase) {
                sc += 5;
                first = low.find(&phrase).or(first);
            }
            if sc > best {
                best = sc;
                // byte offsets of the lower-cased text can differ from the original's; snippet() clamps safely
                best_snip = format!("{}: {}", if role == "user" { "User" } else { "Assistant" }, snippet(text, first.unwrap_or(0)));
            }
            total += sc;
        }
        total += terms.iter().filter(|t| title_l.contains(t.as_str())).count() as i64 * 2;
        if total > 0 {
            if best_snip.is_empty() {
                best_snip = c.turns.first().map(|(_, t)| snippet(t, 0)).unwrap_or_default();
            }
            hits.push((total, c, best_snip));
        }
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.mtime.cmp(&a.1.mtime)));
    hits.truncate(limit);
    hits
}

/// "2026-11-28", "2026-11-28T09:30", "2026-11-28T09:30:00Z" or seconds since 1970 -> seconds since 1970 (UTC).
pub fn parse_time(t: &str) -> Option<i64> {
    let t = t.trim();
    if let Ok(n) = t.parse::<f64>() {
        return Some(n as i64);
    }
    let t = t.trim_end_matches('Z');
    let (date, time) = t.split_once(['T', ' ']).unwrap_or((t, ""));
    let d: Vec<i64> = date.split('-').map(|x| x.parse().ok()).collect::<Option<Vec<_>>>()?;
    if d.len() != 3 || !(1..=12).contains(&d[1]) || !(1..=31).contains(&d[2]) {
        return None;
    }
    let tm: Vec<i64> = if time.is_empty() { vec![] } else { time.split(':').map(|x| x.parse::<f64>().ok().map(|f| f as i64)).collect::<Option<Vec<_>>>()? };
    // days_from_civil (Howard Hinnant), the inverse of memory::iso_utc
    let (y, m, dd) = (d[0] - i64::from(d[1] <= 2), d[1], d[2]);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + tm.first().copied().unwrap_or(0) * 3600 + tm.get(1).copied().unwrap_or(0) * 60 + tm.get(2).copied().unwrap_or(0))
}

fn date_of(secs: i64) -> String {
    crate::memory::iso_utc(secs)
}

fn hit_row(c: &PastChat, snip: &str) -> Value {
    json!({"chat_id": c.chat_id, "session_id": c.session_id, "title": c.title, "date": date_of(c.mtime), "snippet": snip})
}

fn render(rows: &[Value], scan: bool) -> String {
    let mut out = String::new();
    for r in rows {
        let g = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").replace('"', "'");
        out.push_str(&format!("<chat chat_id=\"{}\" title=\"{}\" date=\"{}\">\n{}\n</chat>\n", g("chat_id"), g("title"), g("date"),
                              crate::gates::clean_untrusted(&g("snippet"), "past chat", scan)));
    }
    out
}

fn scope_of(ctx: &ToolContext) -> Option<PastChatScope> {
    ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).past_chats.clone()
}

const OFF: &str = "[error] Past-chat search is off for this chat (incognito, memory off for this chat, or the user turned \
                   \"Search and reference chats\" off). Answer without earlier chats, or ask the user to paste what they need.";

fn emit_hits(ctx: &ToolContext, tool: &str, rows: &[Value]) {
    if let Some(ev) = &ctx.events {
        let cites: Vec<Value> = rows.iter().map(|r| json!({"chat_id": r["chat_id"], "title": r["title"], "date": r["date"]})).collect();
        ev.emit(&ctx.session_id, "past_chats", crate::data!("tool" => tool, "chats" => cites));
    }
}

fn run_search<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let Some(scope) = scope_of(ctx) else { return Ok(OFF.into()) };
        let q = arg_str(&a, "query").unwrap_or_default();
        if q.trim().is_empty() {
            return Ok("[error] conversation_search needs query: the words to look for in earlier chats.".into());
        }
        let n = arg_i64(&a, "max_results").unwrap_or(5).clamp(1, MAX_RESULTS as i64) as usize;
        let s = ctx.settings.clone();
        let (q2, sc) = (q.clone(), scope.clone());
        let hits = tokio::task::spawn_blocking(move || rank(chats_in_scope(&s, &sc), &q2, n)).await.unwrap_or_default();
        if hits.is_empty() {
            return Ok(format!("No earlier chat matches \"{q}\". Try other words, or recent_chats for the latest chats."));
        }
        let rows: Vec<Value> = hits.iter().map(|(_, c, snip)| hit_row(c, snip)).collect();
        emit_hits(ctx, "conversation_search", &rows);
        Ok(format!("{} earlier chat(s) match \"{q}\" (best first). Cite a chat by its title and date when you use it.\n{}",
                   rows.len(), render(&rows, ctx.settings.gates.injection_scan_enabled)))
    })
}

fn run_recent<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let Some(scope) = scope_of(ctx) else { return Ok(OFF.into()) };
        let n = arg_i64(&a, "n").unwrap_or(5).clamp(1, MAX_RECENT as i64) as usize;
        let before = match arg_str(&a, "before").filter(|x| !x.trim().is_empty()) {
            Some(b) => match parse_time(&b) { Some(t) => Some(t), None => return Ok(format!("[error] before: not a date or time: {b} (use 2026-11-28 or 2026-11-28T09:30)")) },
            None => None,
        };
        let after = match arg_str(&a, "after").filter(|x| !x.trim().is_empty()) {
            Some(b) => match parse_time(&b) { Some(t) => Some(t), None => return Ok(format!("[error] after: not a date or time: {b} (use 2026-11-28 or 2026-11-28T09:30)")) },
            None => None,
        };
        let asc = arg_str(&a, "sort_order").as_deref() == Some("asc");
        let s = ctx.settings.clone();
        let mut chats = tokio::task::spawn_blocking(move || chats_in_scope(&s, &scope)).await.unwrap_or_default();
        chats.retain(|c| before.is_none_or(|b| c.mtime < b) && after.is_none_or(|x| c.mtime > x));
        if asc {
            chats.reverse();
        }
        chats.truncate(n);
        if chats.is_empty() {
            return Ok("No earlier chat in that range.".into());
        }
        let rows: Vec<Value> = chats.iter().map(|c| {
            let last = c.turns.iter().rev().find(|(r, _)| r == "assistant").map(|(_, t)| format!("Assistant: {}", snippet(t, 0))).unwrap_or_default();
            hit_row(c, &last)
        }).collect();
        emit_hits(ctx, "recent_chats", &rows);
        Ok(format!("{} recent chat(s), {} first:\n{}", rows.len(), if asc { "oldest" } else { "newest" },
                   render(&rows, ctx.settings.gates.injection_scan_enabled)))
    })
}

/// Words and phrases of a message that asks about an earlier chat or to carry one on (English, Tanglish, Tamil).
const EARLIER_CHAT_WORDS: &[&str] = &["earlier chat", "previous chat", "last chat", "old chat", "other chat", "past chat",
    "another chat", "earlier conversation", "previous conversation", "last conversation", "past conversation", "last time",
    "left off", "where we were", "we discussed", "we talked", "we were working", "we did", "we made", "you said", "you told",
    "you made", "you wrote", "you built", "remember", "recall", "yesterday", "last week", "before", "earlier", "previously",
    "continue", "resume", "pick up", "munnaadi", "munnadi", "munnala", "munnaala", "pazhaya", "palaya", "pazaya", "nethu",
    "nethiku", "netru", "vitta edathula", "vitta idathula", "pesunom", "pesunadh", "pesunath", "pesinom", "sonnen",
    "sonninga", "sonneenga", "pannom", "senjom", "\u{0BAE}\u{0BC1}\u{0BA9}\u{0BCD}\u{0BA9}\u{0BBE}\u{0B9F}\u{0BBF}",
    "\u{0BAE}\u{0BC1}\u{0BA9}\u{0BCD}\u{0BAA}\u{0BC1}", "\u{0BAA}\u{0BB4}\u{0BC8}\u{0BAF}",
    "\u{0BA8}\u{0BC7}\u{0BB1}\u{0BCD}\u{0BB1}\u{0BC1}", "\u{0BA4}\u{0BCA}\u{0B9F}\u{0BB0}\u{0BCD}"];

/// True when the message mentions an earlier chat or carrying one on (a plain word check; when unsure it says yes,
/// which leaves the tools offered as before).
pub fn asks_about_earlier_chat(text: &str) -> bool {
    let t = text.to_lowercase();
    EARLIER_CHAT_WORDS.iter().any(|w| t.contains(w))
}

/// 2026-11-29: both tools are left out of the first message of a new chat unless that message asks about an earlier
/// chat. Owner "fix panu" after the rule below was given to the model twice (the tool texts, then a note with the
/// first message: on a test harness the note reached DeepSeek V4.1 Flash in all 3 chats and it still searched in both
/// that did not ask). Same rule (ha-11817273:5, 11-15: the search runs when the user asks), held in code instead of in
/// the prompt. Not for a later message, past-chat search off, or a fresh session the app starts after an edit with the
/// earlier turns as context ("Earlier in this chat (context only):", bridge context_of).
pub fn new_chat_hides_search(first_in_session: bool, past_chats_on: bool, text: &str) -> bool {
    first_in_session && past_chats_on && !text.contains("Earlier in this chat (context only):\n")
        && !asks_about_earlier_chat(text)
}

/// 2026-11-29 owner "puthu chat la palaya chat memory vantha ok but palaya chat oda continuation varuthu": in a new
/// chat whose message was only "still lagging in few details, try fixing and enhance the scene", the model searched on
/// its own ("or when earlier context would clearly help"), found an older three.js chat, and tried to carry that work
/// on (t_a6aeb09faa). The Help Center (ha-11817273:5, 11-15) has the search run when the user asks for it ("Simply ask
/// Claude to find what you discussed before", "Let's continue where we left off with [project]"); what should carry
/// over on its own is memory (ha-11817273:30). So both tools now run only on such a request.
pub fn tools() -> Vec<Tool> {
    vec![
        Tool { name: "conversation_search", description: "Search the user's earlier chats with you (not this one) for a topic, \
            and get matching excerpts with each chat's title and date. Use it only when the user asks about an earlier chat \
            or to pick one up (\"what did we discuss about...\", \"find our chat about...\", \"continue where we left off \
            with...\"). Each new chat is a fresh start: a message that does not mention an earlier chat (\"fix the scene\", \
            \"still not working\") is about this chat, so do not search for older work to carry on; if it is unclear what \
            the message refers to, ask. Use a few distinctive words as the query, not a sentence.".into(),
            parameters: json!({"type": "object", "properties": {
                "query": {"type": "string", "description": "the words to look for, e.g. \"photosynthesis notes\""},
                "max_results": {"type": "integer", "description": "1-10, default 5"}}, "required": ["query"]}),
            run: run_search, read_only: true, schema_fn: None, available: None },
        Tool { name: "recent_chats", description: "List the user's most recent earlier chats (not this one), newest first, \
            with each chat's title, date and the end of its last answer. Use it only when the user asks for this: \
            \"what were we working on\", \"continue where we left off\", or chats from a time range.".into(),
            parameters: json!({"type": "object", "properties": {
                "n": {"type": "integer", "description": "how many chats, 1-20, default 5"},
                "before": {"type": "string", "description": "only chats last active before this date/time, e.g. 2026-11-20"},
                "after": {"type": "string", "description": "only chats last active after this date/time"},
                "sort_order": {"type": "string", "enum": ["desc", "asc"], "description": "desc = newest first (default)"}}}),
            run: run_recent, read_only: true, schema_fn: None, available: None },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_chat_gets_the_search_only_when_it_asks_for_an_earlier_chat() {
        let s = "still lagging in few details, try fixing and enhance the scene";
        assert!(new_chat_hides_search(true, true, s));
        assert!(new_chat_hides_search(true, true, "voxel fire truck rescuing a cat, three.js"));
        assert!(!new_chat_hides_search(false, true, s), "later messages keep the tools");
        assert!(!new_chat_hides_search(true, false, s), "search off: nothing to hide");
        let regen = format!("Earlier in this chat (context only):\nUser: hi\n\nNew message:\n{s}");
        assert!(!new_chat_hides_search(true, true, &regen), "a fresh session after an edit is the same chat");
        for ask in ["munnaadi voxel fire truck chat-la vitta edathula irundhu continue pannu",
                    "What did we discuss about photosynthesis last time?", "palaya chat-la pesunadha sollu",
                    "Let's continue where we left off", "\u{0BAA}\u{0BB4}\u{0BC8}\u{0BAF} chat"] {
            assert!(!new_chat_hides_search(true, true, ask), "{ask}");
        }
    }

    fn settings(tag: &str) -> (Settings, PathBuf) {
        let d = std::env::temp_dir().join(format!("arc-pastchats-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("trajectories")).unwrap();
        let mut s = Settings::default();
        s.paths.trajectories_dir = d.join("trajectories").display().to_string();
        (s, d)
    }

    fn chat(s: &Settings, sid: &str, user: &str, q: &str, a: &str) {
        let t = Path::new(&s.paths.trajectories_dir);
        std::fs::write(t.join(format!("{sid}.jsonl")), format!("{}\n", json!({"kind": "session_start", "user": user}))).unwrap();
        let st = json!({"messages": [{"role": "user", "content": format!("{q}\n\n[Today's date: 2026-11-28]")},
                                      {"role": "assistant", "content": a}], "user_texts": [q]});
        std::fs::write(t.join(format!("{sid}.state.json")), st.to_string()).unwrap();
    }

    #[test]
    fn chat_id_strips_generation() {
        assert_eq!(chat_id("t_ab12-g3"), "t_ab12");
        assert_eq!(chat_id("t_ab12"), "t_ab12");
        assert_eq!(chat_id("t_ab-gx"), "t_ab-gx");
        assert_eq!(chat_id("-g1"), "-g1");
    }

    #[test]
    fn search_scopes_user_incognito_project_and_current() {
        let (s, d) = settings("scope");
        chat(&s, "t_one-g1", "local", "photosynthesis in leaves", "Chlorophyll absorbs light.");
        chat(&s, "t_two-g1", "local", "incognito photosynthesis", "secret");
        write_meta(&s, "t_two-g1", true, None);
        chat(&s, "t_three-g1", "other", "photosynthesis of another user", "x");
        chat(&s, "t_four-g2", "local", "photosynthesis in the project", "project answer");
        write_meta(&s, "t_four-g2", false, Some("bio"));
        chat(&s, "t_cur-g1", "local", "photosynthesis now", "current");
        let scope = PastChatScope { user: "local".into(), chat_id: "t_cur".into(), project: None };
        let hits = rank(chats_in_scope(&s, &scope), "photosynthesis", 10);
        let ids: Vec<&str> = hits.iter().map(|h| h.1.chat_id.as_str()).collect();
        assert_eq!(ids, vec!["t_one"], "{ids:?}");
        assert_eq!(hits[0].1.title, "photosynthesis in leaves");
        assert!(hits[0].2.contains("photosynthesis"));
        let ps = PastChatScope { project: Some("bio".into()), ..scope.clone() };
        let ids: Vec<String> = rank(chats_in_scope(&s, &ps), "photosynthesis", 10).into_iter().map(|h| h.1.chat_id).collect();
        assert_eq!(ids, vec!["t_four".to_string()]);
        // incognito is sticky
        write_meta(&s, "t_two-g1", false, None);
        assert!(is_incognito(&s, "t_two-g1"));
        assert!(rank(chats_in_scope(&s, &scope), "zzzz", 10).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn times_parse_and_terms_keep_tamil() {
        assert_eq!(parse_time("1970-01-02"), Some(86400));
        assert_eq!(parse_time("2026-11-28T09:30:00Z").map(crate::memory::iso_utc), Some("2026-11-28T09:30:00Z".into()));
        assert_eq!(parse_time("nope"), None);
        assert_eq!(query_terms("ஒளிச்சேர்க்கை, notes!"), vec!["ஒளிச்சேர்க்கை".to_string(), "notes".to_string()]);
    }
}
