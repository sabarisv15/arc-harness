//! Arcnave harness, Rust port. Phase 1: configuration and the model client. The Python harness in
//! D:\arcnave\harness stays the working one until every phase here passes its tests and the app is switched over.

pub mod api;
pub mod approvals;
pub mod config;
pub mod context;
pub mod events;
pub mod fixes;
pub mod gates;
pub mod goal;
pub mod hooks;
pub mod index;
pub mod ingest;
pub mod llm;
pub mod memory;
pub mod netguard;
pub mod netproxy;
pub mod orchestrator;
pub mod parsers;
pub mod prompts;
pub mod pystr;
pub mod pytext;
pub mod readonly;
pub mod pyurl;
pub mod queue;
pub mod repetition;
pub mod sandbox;
pub mod screen;
pub mod shell;
pub mod skills;
pub mod sqlite;
pub mod subagents;
pub mod tools;
pub mod trajectory;
pub mod verdict;
pub mod workspace;
pub mod zipxml;
