# ArcMate

ArcMate is a persistent AI coworker mode of the ArcNave harness (`arc-harness arcmate ...`). Every ArcMate agent is a
harness `Orchestrator` with the harness's tools, skills, approvals, sandbox, compaction and session state. ArcMate adds
the coworker layer around it and lives entirely in `src/arcmate/`; outside that folder it changes one `pub mod` line in
`lib.rs` and one subcommand dispatch in `main.rs`.

## Run

```bash
source ~/.cargo/env; cd harness; cargo build -j 2
./target/debug/arc-harness arcmate serve --config arcmate/arcmate.yaml      # HTTP API + web UI on 127.0.0.1:47950
./target/debug/arc-harness arcmate repl  --config arcmate/arcmate.yaml      # terminal chat (session "repl")
./target/debug/arc-harness arcmate run   --config arcmate/arcmate.yaml [--session S] [--model haiku] "text"
./target/debug/arc-harness arcmate scenarios --config arcmate/arcmate.yaml --deny [--only plan,team] [--model haiku]
./target/debug/arc-harness arcmate models|usage|sessions --config arcmate/arcmate.yaml
./target/debug/arc-harness arcmate fire --config ... <event-name> '{"json":"payload"}'   # fire an event trigger
```

Environment: `ARCMATE_HOME` (data root, default `~/.arcmate`), `ARCMATE_MODEL`, `ARCMATE_PORT`, `ARCMATE_TOKEN`
(bearer token for the API; without it the API is open on loopback only).

## HTTP API (serve)

| route | purpose |
|---|---|
| `GET /health` | status, live sessions, machine RAM/disk, spend per model vs cap |
| `POST /v1/sessions` `{id?, model?, project?}` | open a session |
| `GET/DELETE /v1/sessions/{id}` | session, agents, plan, pending approvals, usage / delete |
| `POST /v1/sessions/{id}/messages` `{text, attachments?, wait?, timeout_s?}` | user message (202, or replies when `wait`) |
| `GET /v1/sessions/{id}/messages?after=N` | the user channel (updates, finals, files, approvals) |
| `GET /v1/sessions/{id}/events` | SSE stream of the session's events |
| `POST /v1/sessions/{id}/interrupt` | stop the running turn |
| `GET /v1/sessions/{id}/approvals`, `POST /v1/approvals/{rid}` `{approved: bool}` or `{answers: [...]}` | confirmations and questions |
| `GET /v1/sessions/{id}/trace`, `/artifacts` | tool trace, versioned shared files |
| `GET /v1/files/{id}` | download a shared file |
| `POST /v1/credentials/{name}` `{value, env?, hosts?}` | secure credential form target (value never reaches a model) |
| `POST /v1/events/{name}` | event trigger (webhooks, `pr:<repo>#<n>` CI changes) that continues the conversation |
| `GET /v1/automations`, `/v1/usage`, `/v1/diagnostics`, `/v1/memories`; `POST /v1/feedback` | admin and analytics |
| `GET /sites/{name}/...` | websites published with `deploy_website` |
| `GET /` | minimal web UI |
| extension routes | `/v1/<area>/...` from `src/arcmate/<area>/` (see `ext.rs`) |

## Architecture

- `runtime.rs`: sessions and agents (root `/root` plus helpers `/root/<name>`), mail with high/low priority, turn loop
  around the harness orchestrator, output contract (every user turn ends with a reply), automatic helper reports,
  interrupt, crash-safe turn input and resume after a restart.
- `tools.rs`: core tools always offered (send_message, update_plan, share_file, spawn/message/list/interrupt/wait
  agents, memory_search/save, tool_catalog, use_tool, exec, exec_wait) plus deferred tools found through
  `tool_catalog` and called through `use_tool` (their schemas cost tokens only when used).
- `gateway.rs`: in-process model gateway every agent talks to. It speaks OpenAI to the harness and OpenAI or
  Anthropic upstream (with prompt-cache breakpoints), retries with backoff, refreshes short-lived egress credentials,
  enforces per-model and per-task spend caps, books exact usage, and hands a failing endpoint's request to its
  `fallback`. Endpoints differ only by config fields (`protocol`, `caps`, `wire_template`), never by model name.
- `store.rs`: SQLite (sessions, messages+FTS, agents, mail, plans, memories+FTS, wiki+FTS, automations, artifacts
  with versions, credentials, usage, diagnostics, kv, trace).
- `scheduler.rs` + `cron.rs`: cron, one-shot and event automations that wake the session's root agent.
- `creds.rs` + `redact.rs`: credentials by handle, injected at execution time, redacted from every output.
- `codemode.rs`: `exec` JavaScript cells (node vm) that call tools in parallel and return only `text()`/`image()`.
- `guard.rs`: resource leases, build lock, kill guard, RAM/disk watchdog with an OOM policy.
- `prompt.rs`: identity, user channel rules, 20 behaviour policies, team rules, helper rules.
- `ext.rs`: extension interface (tools, schema, policies, mail kinds, routes, background start, behaviour hooks).
  Feature areas plug in from `connectors/`, `media_desktop/`, `memory_research/`, `platform/`.
- `scenarios.rs`: the parity suite (plan, team, memory, reminder, skill, confirm_email, browser_file, resume,
  tanglish, codemode, injection, mini_project); results go to `<home>/scenarios/<model>-<stamp>.json|md`.

Skills: user (`<home>/skills`) > project (`<home>/projects/<p>/skills`) > builtin packs (`arcmate/skills`) > harness
skills.
