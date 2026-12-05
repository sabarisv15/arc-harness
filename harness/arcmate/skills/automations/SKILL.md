---
name: automations
description: Recurring tasks, reminders, one-shot future runs and event triggers that continue this conversation. Load before creating or editing any schedule.
---

# Automations

- `schedule` with `kind`: `once` (`at`='YYYY-MM-DD HH:MM' local, or `in_minutes`), `cron` (`cron`='m h dom mon dow', local time), or `event` (`event`='webhook:<name>' fired by `POST /v1/events/<name>`, or 'pr:<owner/repo#n>' for PR CI changes).
- `prompt` is what you will be told when it fires; write it as an instruction to yourself ("Remind the user to stretch").
- When it fires you get a new turn in the same conversation; reply to the user with `send_message` or a final answer.
- `list_automations`, `update_automation` (pause/resume/delete). Confirm with the user before deleting.
