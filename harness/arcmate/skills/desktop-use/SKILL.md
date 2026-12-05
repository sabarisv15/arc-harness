---
name: desktop-use
description: Operate the sandbox desktop (screenshots, mouse, keyboard) for native apps. Load for desktop or GUI tasks.
---

# Desktop use

For native applications, OS dialogs, and visible work the user wants to watch. Web pages go through `browser_session` (load `browser-use`), files through `bash`.

## Loop
1. `computer` {action: "start"} once (virtual desktop), then {action: "launch", cmd: "libreoffice --calc"} for the app.
2. `computer` {action: "screenshot"} to see the screen.
3. Act with coordinates from the latest screenshot only: {action: "click" | "double_click" | "right_click", x, y}, {action: "drag", x, y, x2, y2}, {action: "type", text}, {action: "key", key: "ctrl+s"} (xdotool names: Return, Tab, ctrl+l), {action: "scroll", direction, amount}. Add `screenshot: true` to get a fresh screenshot back with the action.
4. Confirm the effect before the next step. `windows` lists open windows; `cursor` gives the pointer position.

## Watching and sharing
- The user wants to watch: `computer` {action: "share"} returns a view-only live URL; send it as a Markdown link and keep working.
- `computer` {action: "stop"} when the task is done.

## Rules
- One action per step on unfamiliar UIs; batch only on known flows.
- Wait for windows by re-screenshotting, not by long sleeps.
- Login without a saved credential, 2FA, payment entry or a puzzle captcha: `handoff` {action: "start", kind, reason} gives the user a live link; then `handoff` {action: "wait", id, timeout_s}. Take a fresh screenshot after they return.
- Do not close or change the user's unrelated windows or files.
- Consequential actions (send, buy, delete, publish) need `confirm_action` first unless the user approved that exact action.
