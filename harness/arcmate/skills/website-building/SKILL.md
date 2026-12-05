---
name: website-building
description: Build and deploy websites, web apps and dashboards. Load before writing any HTML site.
---

# Website building

For sites, web apps, dashboards, browser games and HTML pages the user will open.

## Build
1. Plan pages/sections and the data in `update_plan`.
2. Create a folder (e.g. `site/`) with `index.html`, `styles.css`, `app.js`; assets local. No build step unless the user asks for a framework; then build to `dist/`.
3. Design: system font stack or one web font; 8px spacing scale; content width ~1100px; mobile-first with a 768px breakpoint; contrast >= 4.5:1; real copy, no lorem ipsum.
4. Dashboards: data in a JSON file loaded by the page; charts with inline SVG or a small vendored library; label axes and units.

## Test before publishing
- Serve in the background: `job_start` {command: "python3 -m http.server 8080 -d site"}.
- `web_browser` {action: "navigate", url: "http://127.0.0.1:8080"}, then `snapshot` and `screenshot` at desktop and mobile widths. Check layout, console errors, broken links and images, empty states.
- `validate_files` on HTML/JSON files.
- Stop the server with `job_kill`.

## Publish
- `deploy_website` {path: "site", name: "<display name>"} (asks the user to confirm). After deploy, a health check of the URL runs automatically and mails you the result; do not tell the user it is live until that check (or your own `fetch_url`) succeeds.
- Share the URL as a Markdown link. Keep the source folder; edits redeploy under the same name.

## Small inline visuals
A single chart or diagram in the chat is `render_widget` (load `visualize`), not a website.
