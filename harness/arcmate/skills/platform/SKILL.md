---
name: platform
description: ArcMate itself: sessions, projects, memory, automations, usage, team members and settings. Load for questions about how ArcMate works or to manage its objects.
---

# ArcMate platform

- Sessions: `list_sessions`, `message_session` (cross-session mail). History is searchable with `memory_search`.
- Projects scope memory, skills and files: `<home>/projects/<name>/`.
- Memory: `memory_save` (facts/preferences), `wiki_write` (long notes), `learn` (consolidate a lesson into the user profile).
- Usage and budget: `budget` (tokens, $ per model/session, caps; `budget_set_cap` to change). HTTP: `GET /v1/usage`.
- Automations: load the `automations` skill. Credentials: load `custom-credentials`.
- Diagnostics: `report_issue` records broken behaviour for the owner; `self_check` checks the setup. `model_council` and `structured_extract` ask several models or pull structured fields.
