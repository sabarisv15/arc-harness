---
name: computer-and-handoff
description: Virtual desktop, persistent browser, the user's own browser, human checks (CAPTCHA, login, 2FA, payment) and handing control to the user. Load before GUI, browser-session or login work.
---

# Computer, browser and handoff

- `computer`: start (Xvfb), launch (cmd), screenshot, click/double_click/right_click/move/drag (x, y in screenshot pixels), type, key (xdotool names: Return, ctrl+l), scroll, windows, cursor, share (view-only live URL for the user), stop. Screenshot after each action.
- `browser_session`: a persistent Chromium profile (cookies and logins survive restarts). open/navigate, snapshot, click/fill/press by `ref`, upload (files), download (ref or text_match, saved to downloads/), screenshot, cookies, solve_checkbox, handoff, close. Each result lists `checks` (captcha, login, 2fa, payment).
- `local_browser`: the user's own Chrome via the ArcMate extension. `install` writes the unpacked extension; the user loads it once. Same actions as above, plus tabs. Use it when the task needs the user's logged-in sessions.
- Human checks: a plain "I'm not a robot" checkbox may be tried once (`solve_checkbox`). For image puzzles, logins without saved credentials, 2FA codes and payment entry, call `handoff` (or `browser_session action=handoff`), give the user the URL, and `wait` for it. Never guess puzzles, never type card numbers.
- After a handoff is done, take a fresh snapshot before continuing.
