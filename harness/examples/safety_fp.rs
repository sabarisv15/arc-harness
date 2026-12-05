//! Runs the input safety screen over a JSON corpus ([{"src", "id", "text"}, ...]) and prints one JSON line per
//! entry with the decision, to measure false positives on benign benchmark prompts and recall on a harmful set:
//!   cargo run --example safety_fp -- corpus.json > decisions.jsonl
use serde_json::{json, Value};

fn main() {
    let path = std::env::args().nth(1).expect("usage: safety_fp <corpus.json>");
    let corpus: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).expect("read corpus")).expect("json");
    for e in corpus {
        let d = arc_harness::safety::screen_input(e["text"].as_str().unwrap_or(""));
        println!("{}", json!({"src": e["src"], "id": e["id"], "blocks": d.blocks, "action": d.action,
            "category": d.category, "rule_id": d.rule_id, "sensitive": d.sensitive}));
    }
}
