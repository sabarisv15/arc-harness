---
name: browser-use
description: Drive a web browser: open pages, click, fill forms, read rendered content. Load before using web_browser.
---

# Browser use

1. Prefer `web_fetch` for reading static pages; use `web_browser` only for JS-rendered pages or interactions.
2. Navigate, then read the page snapshot; act on element refs, not coordinates.
3. Never submit purchases, posts or messages without user confirmation.
4. Logins: ask the user with `ask_user`; never type a stored secret yourself — use `run_with_credential`.
