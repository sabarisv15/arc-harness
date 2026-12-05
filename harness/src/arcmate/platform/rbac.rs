//! Item 72: permissions / RBAC for org deployments. Roles allow or deny `kind:name` globs (kind = tool | skill |
//! connector | model); deny wins; users map to roles; sessions map to users. Config comes from
//! `extensions: {platform: {rbac: {...}}}` in arcmate.yaml; no config = allow all (single-owner install).
//!
//! ```yaml
//! extensions:
//!   platform:
//!     rbac:
//!       default_role: member
//!       users: {alice: admin, bob: analyst}
//!       roles:
//!         admin: {allow: ["*"]}
//!         member: {allow: ["tool:*", "skill:*"], deny: ["tool:deploy_website", "connector:*"]}
//!         analyst: {inherit: member, allow: ["connector:gsheets"]}
//! ```

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Role {
    pub inherit: String,
    pub allow: Vec<String>,
    pub deny: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Policy {
    pub default_role: String,
    pub users: BTreeMap<String, String>,
    pub roles: BTreeMap<String, Role>,
}

/// `*` matches any run of characters; matching is case-insensitive.
pub fn glob(pat: &str, s: &str) -> bool {
    let (p, s) = (pat.to_lowercase(), s.to_lowercase());
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == s;
    }
    let mut pos = 0usize;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 {
            if !s.starts_with(part) {
                return false;
            }
            pos = part.len();
        } else if i == parts.len() - 1 {
            return s.len() >= pos + part.len() && s[pos..].ends_with(part);
        } else {
            match s[pos..].find(part) {
                Some(j) => pos += j + part.len(),
                None => return false,
            }
        }
    }
    true
}

impl Policy {
    pub fn from_config(v: &Value) -> Option<Policy> {
        let r = v.get("rbac")?;
        serde_json::from_value(r.clone()).ok()
    }

    pub fn role_of(&self, user: &str) -> String {
        self.users.get(user).cloned().unwrap_or_else(|| if self.default_role.is_empty() { "member".into() } else { self.default_role.clone() })
    }

    /// Rules of a role with its inherited chain (cycle-safe).
    fn rules(&self, role: &str) -> (Vec<String>, Vec<String>) {
        let (mut allow, mut deny) = (vec![], vec![]);
        let mut cur = role.to_string();
        let mut seen = std::collections::HashSet::new();
        while let Some(r) = self.roles.get(&cur) {
            if !seen.insert(cur.clone()) {
                break;
            }
            allow.extend(r.allow.iter().cloned());
            deny.extend(r.deny.iter().cloned());
            if r.inherit.is_empty() {
                break;
            }
            cur = r.inherit.clone();
        }
        (allow, deny)
    }

    pub fn allows(&self, user: &str, kind: &str, name: &str) -> Result<(), String> {
        let role = self.role_of(user);
        if !self.roles.contains_key(&role) {
            return Err(format!("[denied] role '{role}' of user '{user}' is not defined; ask an admin"));
        }
        let key = format!("{kind}:{name}");
        let (allow, deny) = self.rules(&role);
        if let Some(d) = deny.iter().find(|p| glob(p, &key)) {
            return Err(format!("[denied] {key} is blocked for role '{role}' (rule {d}); ask an org admin for access"));
        }
        if allow.iter().any(|p| p == "*" || glob(p, &key)) {
            return Ok(());
        }
        Err(format!("[denied] {key} is not allowed for role '{role}'; ask an org admin for access"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pol() -> Policy {
        Policy::from_config(&json!({"rbac": {"default_role": "member", "users": {"alice": "admin", "bob": "analyst"},
            "roles": {"admin": {"allow": ["*"]},
                      "member": {"allow": ["tool:*", "skill:*"], "deny": ["tool:deploy_website", "connector:*"]},
                      "analyst": {"inherit": "member", "allow": ["connector:gsheets"]}}}})).unwrap()
    }

    #[test]
    fn globbing() {
        assert!(glob("tool:*", "tool:x"));
        assert!(glob("connector:g*s", "connector:gsheets"));
        assert!(!glob("connector:g*s", "connector:gmail"));
        assert!(glob("*", "anything"));
        assert!(glob("Tool:Git_*", "tool:git_commit"));
    }

    #[test]
    fn roles_and_inheritance() {
        let p = pol();
        assert!(p.allows("alice", "connector", "salesforce").is_ok());
        assert!(p.allows("carol", "tool", "web_search").is_ok());
        assert!(p.allows("carol", "tool", "deploy_website").unwrap_err().contains("blocked"));
        assert!(p.allows("carol", "connector", "gsheets").is_err());
        // analyst inherits member's deny connector:* and deny wins over its own allow
        assert!(p.allows("bob", "connector", "gsheets").is_err());
        assert!(p.allows("bob", "skill", "finance").is_ok());
        assert!(p.allows("carol", "model", "big").unwrap_err().contains("not allowed"));
        let mut p2 = p.clone();
        p2.users.insert("dave".into(), "ghost".into());
        assert!(p2.allows("dave", "tool", "x").unwrap_err().contains("not defined"));
    }
}
