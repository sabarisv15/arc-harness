---
name: desktop-use
description: Operate the sandbox desktop (screenshots, mouse, keyboard) for native apps. Load for desktop or GUI tasks.
---

# Desktop use

For native applications, OS dialogs, and visible work the user wants to watch.

## Loop
1. `desktop` {action: "screenshot"} to see the screen (the image is attached to the result).
2. Act: `desktop` {action: "click", x, y}, {action: "type", text}, {action: "key", text: "ctrl+s"}.
3. Screenshot again to confirm the effect before the next step. Coordinates come from the latest screenshot only.

## Rules
- Prefer `web_browser` for web pages and `bash` for files; the desktop is for what only a GUI can do.
- One action per step on unfamiliar UIs; batch only on known flows.
- Wait for windows by re-screenshotting, not by long sleeps.
- Login, 2FA, payment or anything only the user can do: `desktop` {action: "handoff"} with a one-line reason; continue when they return.
- Do not close or change the user's unrelated windows or files.
- Consequential actions (send, buy, delete, publish) need `confirm_action` first.
