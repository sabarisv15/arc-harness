//! P4 (2026-11-25): compaction the user asks for, outside a run.
//!
//! - `/compact [focus]` and `POST /sessions/{id}/compact` (commands.md:72; context-window.md:89): summarise the
//!   conversation so far, the focus text guiding the summary; PreCompact / PostCompact fire with trigger "manual"
//!   (hooks.md:3489-3547).
//! - Rewind "Summarize from here" / "Summarize up to here" (checkpointing.md:37-38, 43-45, 55-61): compress the
//!   conversation from, or before, a selected user message; files are not touched.
//! - A `/context`-style usage split (commands.md:74; context-window.md:101): system prompt, instructions, memory, skills,
//!   environment, messages and tool definitions, in estimated tokens.

use super::*;

impl Orchestrator {
    /// Index of the typed user message number `user_turn` (0-based; negative from the end), moved back over the image
    /// messages in front of it (as `rewind` cuts).
    fn user_cut(&self, user_turn: i64) -> Result<usize, String> {
        let idx: Vec<usize> = self.ctx.messages.iter().enumerate()
            .filter(|(_, m)| m.get("role").and_then(Value::as_str) == Some("user") && m.get("content").is_some_and(Value::is_string))
            .map(|(i, _)| i).collect();
        if idx.is_empty() {
            return Err("IndexError: no user message in this chat".into());
        }
        let n = idx.len() as i64;
        if !(-n <= user_turn && user_turn < n) {
            return Err(format!("IndexError: user_turn {user_turn} out of range: this chat has {n} user messages"));
        }
        let mut cut = idx[user_turn.rem_euclid(n) as usize];
        while cut > 0 && self.ctx.messages[cut - 1].get("role").and_then(Value::as_str) == Some("user")
            && self.ctx.messages[cut - 1].get("content").is_some_and(Value::is_array) {
            cut -= 1;
        }
        Ok(cut)
    }

    /// A summary the user asked for: PreCompact(manual) first (a block refuses it: hooks.md:3497 "For a manual
    /// /compact, the stderr message is shown to the user"), then the summary of messages[lo..hi], then PostCompact
    /// (manual) and SessionStart(compact), whose notes go with the next request.
    async fn manual_summary(&mut self, lo: usize, hi: usize, keep_users: bool, instructions: Option<&str>, what: &str)
                            -> Result<Value, String> {
        let before = self.ctx.estimated_tokens();
        if !self.ctx.pre_compact_as("manual", instructions).await {
            return Err("compaction blocked by a PreCompact hook".into());
        }
        self.sync_loaded_deferred();
        let llm = self.active_llm().clone();
        let n = self.ctx.compactions;
        let r = self.ctx.summarize_span(&llm, lo, hi, keep_users).await;
        self.ctx.summary_extra.clear();
        self.take_aux_usage();
        r?;
        let summarized = self.ctx.compactions > n;
        let after = self.ctx.estimated_tokens();
        let mut info = Map::new();
        info.insert("trigger".into(), json!("manual"));
        info.insert("kind".into(), json!(what));
        info.insert("summarized".into(), json!(summarized));
        info.insert("tokens_before".into(), json!(before));
        info.insert("tokens_after".into(), json!(after));
        if let Some(i) = instructions.filter(|i| !i.trim().is_empty()) {
            info.insert("instructions".into(), json!(head(i, 2000)));
        }
        self.traj.record("compaction", Value::Object(info.clone()));
        self.emit("compaction", info.clone());
        if summarized {
            let mut pending: Vec<Note> = vec![stored(self.compacted_note().await)];
            self.after_compaction_as(&mut pending, "manual").await;
            self.hook_carry.extend(pending.into_iter().map(|n| n.text));
        }
        self.save_state();
        info.insert("ok".into(), json!(true));
        info.insert("summary".into(), json!(if summarized { self.ctx.last_summary.clone() } else { String::new() }));
        Ok(Value::Object(info))
    }

    fn ensure_loaded(&mut self) -> Result<(), String> {
        if self.ctx.messages.is_empty() {
            self.load_state().map_err(|e| e.0)?;
        }
        Ok(())
    }

    /// `/compact [instructions]`: the whole conversation so far becomes one summary (the user's typed messages stay
    /// verbatim, as every compaction of this harness keeps them).
    /// Source: commands.md:72 "Free up context by summarizing the conversation so far. Optionally pass focus
    /// instructions for the summary"; context-window.md:89.
    pub async fn compact_now(&mut self, instructions: Option<&str>) -> Result<Value, String> {
        self.ensure_loaded()?;
        let len = self.ctx.messages.len();
        self.manual_summary(0, len, true, instructions, "compact").await
    }

    /// Rewind "Summarize from here" (`from`) or "Summarize up to here" for user message `user_turn` (0-based).
    /// Source: checkpointing.md:37 - from here: the conversation from this point forward becomes a summary, and the
    /// selected prompt goes back to the input (checkpointing.md:43); checkpointing.md:38 - up to here: the conversation
    /// before this point becomes a summary, later messages intact, input empty (checkpointing.md:45). Files on disk do
    /// not change (checkpointing.md:57).
    pub async fn summarize_turns(&mut self, user_turn: i64, from: bool, instructions: Option<&str>) -> Result<Value, String> {
        self.ensure_loaded()?;
        let cut = self.user_cut(user_turn)?;
        let prompt = self.ctx.messages.get(cut..).unwrap_or(&[]).iter()
            .find(|m| m.get("role").and_then(Value::as_str) == Some("user") && m.get("content").is_some_and(Value::is_string))
            .and_then(|m| m.get("content").and_then(Value::as_str)).unwrap_or("").to_string();
        let len = self.ctx.messages.len();
        let mut out = if from {
            self.manual_summary(cut, len, false, instructions, "summarize_from").await?
        } else {
            self.manual_summary(0, cut, true, instructions, "summarize_upto").await?
        };
        if from {
            self.had_answer = self.ctx.messages.iter().any(|m| m.get("role").and_then(Value::as_str) == Some("assistant")
                && crate::llm::is_falsy(m.get("tool_calls")));
            out["message"] = json!(prompt);
        }
        out["user_turn"] = json!(user_turn);
        Ok(out)
    }

    /// What fills the context window now, in estimated tokens (commands.md:74 `/context`).
    pub fn context_usage(&self) -> Value {
        let t = |s: &str| if s.is_empty() { 0 } else { estimate_tokens(s) };
        let tools: i64 = self.schemas().iter().map(|s| estimate_tokens(&s.to_string())).sum();
        let messages: i64 = self.ctx.messages.iter().map(msg_tokens).sum();
        let summaries = self.ctx.messages.iter().filter(|m| m.get("content").and_then(Value::as_str)
            .is_some_and(|c| c.starts_with("[Conversation summary"))).count();
        let parts = json!({
            "system": t(&self.ctx.system), "instructions": t(&self.ctx.instructions), "memory": t(&self.ctx.memory),
            "skills": t(&self.ctx.skills_index), "environment": t(&self.ctx.env_tail), "tools": tools, "messages": messages,
        });
        let total: i64 = parts.as_object().unwrap().values().filter_map(Value::as_i64).sum();
        json!({"tokens": parts, "total": total, "counted_total": self.ctx.total_tokens(), "message_count": self.ctx.messages.len(),
               "summaries": summaries, "compactions": self.ctx.compactions, "estimated": true})
    }
}
