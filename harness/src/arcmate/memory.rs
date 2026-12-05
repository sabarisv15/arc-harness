//! Long-term memory as context: the per-session block injected after the static prompt (pinned records, the
//! consolidated user profile, the wiki index, recent learnings), and the learning consolidation (item 30).

use super::store::Store;

pub fn slug(s: &str) -> String {
    let mut out: String = s.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    let out = out.trim_matches('-').chars().take(60).collect::<String>();
    if out.is_empty() { "page".into() } else { out }
}

const PROFILE: &str = "user-profile";
const MAX_LEARNINGS: usize = 20;

/// Add one learning to the user-profile wiki page's "Recent learnings" list (deduplicated, newest last, bounded).
/// Older entries roll into "Earlier learnings" so the page stays a consolidated summary.
pub fn learn(st: &Store, learning: &str, session: &str) {
    let l = super::redact::redact(learning.trim());
    if l.is_empty() {
        return;
    }
    let page = st.wiki_get(PROFILE).unwrap_or_else(|| "# User profile\n\n## Summary\n\n## Recent learnings\n".into());
    let (head, rest) = match page.find("## Recent learnings") {
        Some(i) => (page[..i].to_string(), page[i + "## Recent learnings".len()..].to_string()),
        None => (page.clone() + "\n", String::new()),
    };
    let mut items: Vec<String> = rest.lines().filter_map(|x| x.trim().strip_prefix("- ").map(String::from)).collect();
    let key = l.to_lowercase();
    items.retain(|x| x.to_lowercase() != key);
    items.push(l.clone());
    let mut head = head;
    while items.len() > MAX_LEARNINGS {
        let old = items.remove(0);
        if !head.contains("## Earlier learnings") {
            head = head.trim_end().to_string() + "\n\n## Earlier learnings\n";
        }
        head = head.trim_end().to_string() + &format!("\n- {old}\n");
    }
    let body = format!("{}\n\n## Recent learnings\n{}\n", head.trim_end(), items.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n"));
    let _ = st.wiki_put(PROFILE, "global", "User profile", &body);
    st.kv_set("last_learning", &format!("{session}: {l}"));
}

/// The memory block for an agent's context. Bounded so it never dominates the prompt.
pub fn context_block(st: &Store, project: &str) -> String {
    let mut scopes = vec!["global".to_string()];
    if !project.is_empty() {
        scopes.push(format!("project:{project}"));
    }
    let mut out = String::new();
    let pinned: Vec<String> = st.memories(&scopes, 40).into_iter().filter(|m| m["pinned"].as_i64() == Some(1) || m["pinned"] == true)
        .take(15).map(|m| format!("- [{}] {}: {}", m["id"], m["title"].as_str().unwrap_or(""), m["body"].as_str().unwrap_or("")))
        .collect();
    let recent: Vec<String> = st.memories(&scopes, 8).into_iter().filter(|m| !(m["pinned"].as_i64() == Some(1) || m["pinned"] == true))
        .map(|m| format!("- [{}] {}", m["id"], m["title"].as_str().unwrap_or(""))).collect();
    if let Some(p) = st.wiki_get(PROFILE) {
        let short: String = p.chars().take(2500).collect();
        out += &format!("<user_profile source=\"wiki:{PROFILE}\">\n{}\n</user_profile>\n", short.trim());
    }
    if !pinned.is_empty() {
        out += &format!("<pinned_memories>\n{}\n</pinned_memories>\n", pinned.join("\n"));
    }
    if !recent.is_empty() {
        out += &format!("<recent_memories hint=\"memory_search / memory_read for details\">\n{}\n</recent_memories>\n", recent.join("\n"));
    }
    let idx: Vec<String> = st.wiki_index(30).into_iter().map(|w| format!("{} ({})", w["slug"].as_str().unwrap_or(""), w["title"].as_str().unwrap_or(""))).collect();
    if !idx.is_empty() {
        out += &format!("<wiki_index>{}</wiki_index>\n", idx.join("; "));
    }
    if out.is_empty() {
        return String::new();
    }
    format!("<memory note=\"from earlier sessions; a hint, verify changeable facts\">\n{out}</memory>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learning_consolidates() {
        let d = std::env::temp_dir().join(format!("am_mem_{}", std::process::id()));
        let st = Store::open(&d).unwrap();
        for i in 0..25 {
            learn(&st, &format!("likes thing {i}"), "s");
        }
        learn(&st, "likes thing 24", "s");
        let p = st.wiki_get(PROFILE).unwrap();
        assert!(p.contains("## Earlier learnings") && p.contains("- likes thing 0"));
        assert_eq!(p.matches("likes thing 24").count(), 1);
        st.add_memory("global", "preference", "Prefers Tanglish", "reply in Tanglish", "", true, "s");
        let c = context_block(&st, "");
        assert!(c.contains("pinned_memories") && c.contains("user_profile") && c.contains("wiki_index"));
        let _ = std::fs::remove_dir_all(d);
        assert_eq!(slug("User Profile!"), "user-profile");
    }
}
