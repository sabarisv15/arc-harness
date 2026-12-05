//! ArcMate: a persistent AI coworker mode of arc-harness (`arc-harness arcmate ...`).
//!
//! ArcMate runs on the harness: every agent is a harness `Orchestrator` with the harness's tools, skills, approvals,
//! sandbox, compaction and session state. This module adds the coworker layer around it: identity and policies,
//! the user channel, a team of agents with mail, long-term memory and wiki, automations, credentials by handle,
//! deferred tools and code mode, a model gateway (any OpenAI-compatible or Anthropic endpoint, by capability
//! flags only), an HTTP API, a CLI and a parity scenario suite. It is additive: nothing outside `src/arcmate/`
//! changes except one `pub mod` line and one subcommand dispatch.

// Style-only lints that the store/tool signatures and module docs trip; correctness lints stay on.
#![allow(clippy::too_many_arguments, clippy::type_complexity, clippy::doc_lazy_continuation, clippy::doc_overindented_list_items)]

pub mod cli;
pub mod supervise;
pub mod durable;
pub mod codemode;
pub mod config;
pub mod creds;
pub mod cron;
pub mod extras;
pub mod gateway;
pub mod guard;
pub mod http;
pub mod memory;
pub mod prompt;
pub mod redact;
pub mod runtime;
pub mod scenarios;
pub mod scheduler;
pub mod search;
pub mod server;
pub mod store;
pub mod tools;

// extension interface + the parallel feature areas (each owned by one builder; see ext.rs)
pub mod ext;
pub mod connectors;
pub mod media_desktop;
pub mod hygiene;
pub mod memory_research;
pub mod platform;
pub mod orch;
