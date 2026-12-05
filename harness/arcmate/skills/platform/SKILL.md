---
name: platform
description: ArcMate itself: sessions, projects, memory, automations, usage, team members and settings. Load for questions about how ArcMate works or to manage its objects.
---

# ArcMate platform

- Sessions: `list_sessions`, `message_session` (cross-session mail). History is searchable with `memory_search`.
- Projects scope memory, skills and files: `<home>/projects/<name>/`.
- Memory: `memory_save` (facts/preferences), `wiki_write` (long notes), `learn` (consolidate a lesson into the user profile).
- Usage and budget: `usage_report` (tokens, $ per model/session, caps). HTTP: `GET /v1/usage`.
- Automations: load the `automations` skill. Credentials: load `custom-credentials`.
- Diagnostics: `diagnostic` records broken behaviour for the owner.
