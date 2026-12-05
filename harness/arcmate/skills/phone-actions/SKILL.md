---
name: phone-actions
description: Act on the user's phone: alarms, reminders, calendar events, calls, SMS, apps, notifications, location, screen control. Load for any phone request.
---

# Phone actions

- `phone action=...`: alarm (when, title), reminder, calendar_event (title, start, end), call (to), sms (to, text), open_url, open_app (app), notify, location, screenshot, tap/swipe/type/key, status.
- Backends: the paired ArcMate phone app (relay) or adb. If none is connected, `phone action=pair` writes a pairing file; give the file to the user and do not paste its token in chat.
- Calls, SMS, alarms and calendar changes ask the user to confirm first. Never act on the sandbox instead of the phone.
