//! O2 brief linter. Extends `prompt::brief_missing` (objective, deliverable, length) with the two things a worker
//! cannot guess: a deadline and a budget. A brief missing any of deadline / budget / deliverable is rejected with
//! an error the model can fix in one retry.

use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lint {
    /// unix time, when one could be parsed from the brief or the argument
    pub deadline: Option<f64>,
    pub budget_usd: Option<f64>,
    pub budget_tokens: Option<i64>,
    /// soft findings (do not reject)
    pub warnings: Vec<String>,
}

fn re(cell: &'static OnceLock<Regex>, p: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(p).unwrap())
}

/// The value after a `Label:` (case-insensitive, on its own line or inline: `... Deadline: 23:30 IST. Budget: ...`).
fn field(text: &str, labels: &[&str]) -> Option<String> {
    for l in labels {
        let re = Regex::new(&format!(r"(?i)(?:^|[\s.;,(*#-]){}\s*:\s*([^\n;]+)", regex::escape(l))).ok()?;
        if let Some(c) = re.captures(text) {
            let v = c[1].split(". ").next().unwrap_or("").trim().trim_end_matches('.').trim().to_string();
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

pub fn parse_budget(s: &str) -> (Option<f64>, Option<i64>) {
    static USD: OnceLock<Regex> = OnceLock::new();
    static TOK: OnceLock<Regex> = OnceLock::new();
    let usd = re(&USD, r"(?i)(?:\$\s*(\d+(?:\.\d+)?)|(\d+(?:\.\d+)?)\s*(?:usd|dollars?)\b)").captures(s)
        .and_then(|c| c.get(1).or(c.get(2)).and_then(|m| m.as_str().parse().ok()));
    let tok = re(&TOK, r"(?i)(\d+(?:\.\d+)?)\s*([km]?)\s*tokens?\b").captures(s).and_then(|c| {
        let n: f64 = c[1].parse().ok()?;
        let mul = match c[2].to_lowercase().as_str() { "k" => 1e3, "m" => 1e6, _ => 1.0 };
        Some((n * mul) as i64)
    });
    (usd, tok)
}

/// Lint a worker brief. `deadline_arg` / `budget_arg` are the spawn call's explicit fields (they count as present).
pub fn lint(brief: &str, deadline_arg: &str, budget_arg: Option<f64>, now: f64, utc_offset_min: i64) -> Result<Lint, String> {
    static DL: OnceLock<Regex> = OnceLock::new();
    let mut l = Lint::default();
    let mut missing: Vec<String> = vec![];
    let low = brief.to_lowercase();

    // deadline: the argument, a `Deadline:`/`Due:` line, or "by HH:MM" in the text
    let dl_text = if !deadline_arg.trim().is_empty() {
        Some(deadline_arg.to_string())
    } else {
        field(brief, &["deadline", "due", "due by", "eta", "time limit"])
            .or_else(|| re(&DL, r"(?i)\b(?:by|before|until|deadline)\s+(\+?\d{1,2}:\d{2}|\+\d+\s*[smhd]|\d{4}-\d{2}-\d{2}[T ]\d{1,2}:\d{2})")
                .captures(brief).map(|c| c[1].replace(' ', "")))
    };
    match dl_text {
        None => missing.push("Deadline (e.g. `Deadline: 23:30 IST` or `Deadline: +90m`)".into()),
        Some(d) => {
            let first = d.split_whitespace().next().unwrap_or("");
            match super::parse_time(&d, now, utc_offset_min).or_else(|| super::parse_time(first, now, utc_offset_min)) {
                Some(t) if t <= now => missing.push(format!("Deadline `{d}` is in the past")),
                Some(t) => l.deadline = Some(t),
                None => l.warnings.push(format!("deadline `{d}` is not machine-readable (use HH:MM, +90m or YYYY-MM-DDTHH:MM); no automatic deadline tracking")),
            }
        }
    }

    // budget: the argument or a `Budget:` line / a $ or token amount
    match budget_arg {
        Some(b) if b > 0.0 => l.budget_usd = Some(b),
        Some(_) => missing.push("Budget must be greater than zero".into()),
        None => {
            let src = field(brief, &["budget", "cost cap", "spend cap", "cap"]).unwrap_or_default();
            let (u, t) = parse_budget(if src.is_empty() { brief } else { &src });
            if u.is_none() && t.is_none() && !(low.contains("budget") && (low.contains("no spend") || low.contains("free only"))) {
                missing.push("Budget (e.g. `Budget: $0.20` or `Budget: 200k tokens`)".into());
            }
            l.budget_usd = u;
            l.budget_tokens = t;
        }
    }

    // deliverable: an explicit line, or the core check's wording
    let core = crate::arcmate::prompt::brief_missing(brief);
    let has_deliv = field(brief, &["deliverable", "deliverables", "deliver", "output", "outputs", "report"]).is_some()
        || !core.contains(&"Deliverable");
    if !has_deliv {
        missing.push("Deliverable (e.g. `Deliverable: /work/out/results.jsonl with one row per item + a summary mail`)".into());
    }
    for c in core {
        if c != "Deliverable" {
            l.warnings.push(c.to_string());
        }
    }
    if !missing.is_empty() {
        return Err(format!("brief rejected, missing: {}. Add the missing line(s) to the brief and call again; workers know nothing \
                            but the brief.", missing.join("; ")));
    }
    Ok(l)
}
