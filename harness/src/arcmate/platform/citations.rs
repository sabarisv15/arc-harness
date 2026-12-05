//! Item 23: citations. Sources are the URLs that tool results in this session actually returned (search hits,
//! fetched pages, read from the trace). `lint` checks a draft answer against the citation rule: inline Markdown
//! links with natural anchor text, no generic anchors ("source", "link", "[1]"), no raw-URL anchors or bare URLs, no
//! separate References section, and no link that never appeared in a tool result (likely invented).

use regex::Regex;
use std::collections::BTreeSet;
use std::sync::OnceLock;

fn url_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"https?://[^\s<>"'`\)\]\\]+"#).unwrap())
}

fn link_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\[([^\]]*)\]\((https?://[^\s\)]+)\)").unwrap())
}

pub fn norm_url(u: &str) -> String {
    let u = u.trim_end_matches(['.', ',', ';', ':']).trim_end_matches('/');
    let u = u.split('#').next().unwrap_or(u);
    u.replacen("http://", "https://", 1).replacen("https://www.", "https://", 1).to_lowercase()
}

pub fn urls_in(text: &str) -> BTreeSet<String> {
    url_re().find_iter(text).map(|m| norm_url(m.as_str())).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub kind: &'static str,
    pub detail: String,
}

const GENERIC: &[&str] = &["source", "sources", "link", "here", "this", "this link", "click here", "website", "page", "article", "ref", "reference", "url"];

pub fn lint(answer: &str, known: &BTreeSet<String>) -> Vec<Issue> {
    let mut out = vec![];
    let mut linked = BTreeSet::new();
    let numeric = Regex::new(r"^\[?\d+\]?$").unwrap();
    for c in link_re().captures_iter(answer) {
        let (anchor, url) = (c[1].trim().to_string(), c[2].to_string());
        linked.insert(norm_url(&url));
        let a = anchor.to_lowercase();
        if GENERIC.contains(&a.as_str()) || numeric.is_match(&a) || a.is_empty() {
            out.push(Issue { kind: "generic_anchor", detail: format!("[{anchor}]({url}): use the source's name or a descriptive phrase") });
        } else if a.starts_with("http") || a.starts_with("www.") {
            out.push(Issue { kind: "raw_url_anchor", detail: format!("[{anchor}]: anchor text must not be a raw URL") });
        }
        let n = norm_url(&url);
        if !known.is_empty() && !known.contains(&n) && !known.iter().any(|k| n.starts_with(k.as_str()) || k.starts_with(n.as_str())) {
            out.push(Issue { kind: "unknown_url", detail: format!("{url} was not returned by any tool in this session; do not invent links") });
        }
    }
    // bare URLs outside Markdown links
    let stripped = link_re().replace_all(answer, "");
    for m in url_re().find_iter(&stripped) {
        out.push(Issue { kind: "bare_url", detail: format!("{}: wrap it as [Name](url)", m.as_str()) });
    }
    let lower = answer.to_lowercase();
    if Regex::new(r"(?m)^\s*(#+\s*)?(\*\*)?(references|sources|citations|bibliography)(\*\*)?:?\s*$").unwrap().is_match(&lower) {
        out.push(Issue { kind: "references_section", detail: "cite inline after each sentence instead of a separate references section".into() });
    }
    if linked.is_empty() && !known.is_empty() && answer.split_whitespace().count() > 40 {
        out.push(Issue { kind: "no_citations", detail: "tool results were used but the answer cites nothing".into() });
    }
    out
}

pub fn render(issues: &[Issue]) -> String {
    if issues.is_empty() {
        return "citations ok".into();
    }
    issues.iter().map(|i| format!("- {}: {}", i.kind, i.detail)).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lint_rules() {
        let known = urls_in("results: https://www.worldbank.org/en/data and https://imf.org/report#x");
        assert!(known.contains("https://worldbank.org/en/data"));
        let good = "Growth was 5% ([World Bank](https://worldbank.org/en/data)), per the [IMF](https://www.imf.org/report).";
        assert!(lint(good, &known).is_empty(), "{:?}", lint(good, &known));
        let bad = "Growth was 5% ([source](https://worldbank.org/en/data)). See https://x.com/a and [https://imf.org](https://imf.org/report) \
                   and [Made Up](https://fake.example/z).\n\n## References\n";
        let kinds: Vec<&str> = lint(bad, &known).iter().map(|i| i.kind).collect();
        for k in ["generic_anchor", "bare_url", "raw_url_anchor", "unknown_url", "references_section"] {
            assert!(kinds.contains(&k), "missing {k}: {kinds:?}");
        }
        let long_uncited = "word ".repeat(50);
        assert_eq!(lint(&long_uncited, &known)[0].kind, "no_citations");
        assert!(lint(&long_uncited, &BTreeSet::new()).is_empty());
        assert_eq!(render(&[]), "citations ok");
    }
}
