---
name: automations
description: Recurring tasks, reminders, one-shot future runs and event triggers that continue this conversation. Load before creating or editing any schedule.
---

# Automations

An automation wakes you later and continues this conversation with its prompt.

## Create
- One-shot: `schedule` {kind: "once", at: "YYYY-MM-DD HH:MM" (user's local time) or in_minutes, prompt, name}.
- Recurring: `schedule` {kind: "cron", cron: "m h dom mon dow" (local time), prompt, name}. Weekdays 9:00 = `0 9 * * 1-5`; first of month 8:30 = `30 8 1 * *`.
- Event: `schedule` {kind: "event", event: "webhook:<name>" or "pr:<owner/repo#n>", prompt}.
- The prompt must stand alone: what to do, where results go, what counts as news ("only message me if the price drops below 120").
- Time zone: the turn context gives the user's zone; state the time back in it ("every weekday at 9:00 AM IST").

## Manage
- `list_automations`; `update_automation` {id, action: pause | resume | delete}.
- Check for a duplicate before creating; update it instead.

## Built-in follow-through
- After you open a PR (`gh pr create`, `git_pr`), a PR watch starts by itself and mails you when CI finishes or fails, a review or comment arrives, or it merges. `watch_list` shows them, `watch_stop` ends one, `pr_watch` {pr} starts one manually.
- `site_deploy` checks the deployed URL itself (the `check` field); re-check later with `site_status` {action: "check"}.
- Do not poll these yourself and do not sleep waiting for them.

## Reminders
"Remind me to X at T" = `schedule` once with prompt "Remind the user: X"; when it fires, send a short friendly message.

Tell the user what was set up in one sentence: what, when, and how they will hear about it.
