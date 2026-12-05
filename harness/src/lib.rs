//! Arcnave harness, Rust port. Phase 1: configuration and the model client. The Python harness in
//! D:\arcnave\harness stays the working one until every phase here passes its tests and the app is switched over.
//!
//! Locks (audit H3, 2026-11-29): every std Mutex / RwLock is taken with
//! `.lock().unwrap_or_else(std::sync::PoisonError::into_inner)`, not `.unwrap()`. A panic while a guard is held
//! poisons the lock, and with `.unwrap()` every later caller panicked too; Rust std docs (std::sync::PoisonError,
//! "into_inner: consumes this error indicating that a lock is poisoned, returning the underlying guard to allow access
//! regardless") document recovering the guard, which keeps the rest of the app working after one failed run.

pub mod adapter;
pub mod api;
pub mod applog;
pub mod arcmate;
pub mod checkpoints;
pub mod approvals;
pub mod automode;
pub mod bridge;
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
pub mod mcp;
pub mod mcp_http;
pub mod mcp_oauth;
pub mod memory;
pub mod netguard;
pub mod netproxy;
pub mod orchestrator;
pub mod parsers;
pub mod permrules;
pub mod plugins;
pub mod prompts;
pub mod prompts_p0b;
pub mod prompts_rw;
pub mod pystr;
pub mod pytext;
pub mod readonly;
pub mod project_memory;
pub mod pyurl;
pub mod queue;
pub mod repetition;
pub mod safety;
pub mod sandbox;
pub mod screen;
pub mod soffice;
pub mod shell;
pub mod skillmgr;
pub mod skills;
pub mod sqlite;
pub mod subagents;
pub mod tools;
pub mod trajectory;
pub mod verdict;
pub mod workspace;
pub mod zipxml;
#[cfg(test)]
mod hygiene_tests;
