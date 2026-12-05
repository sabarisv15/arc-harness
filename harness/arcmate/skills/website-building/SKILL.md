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
5. Backend apps listen on `$PORT` (127.0.0.1) and honour `$BASE_PATH`; keys come from secrets, never from client-side JS.

## Preview and test before publishing
- `port_expose` {action: "serve", cmd: "python3 -m http.server $PORT", dir: "site"} runs it on the host and returns a preview URL (servers started in `bash` are not reachable).
- `browser_session` {action: "open", url: <preview URL>}, then `snapshot` and `screenshot` (desktop and narrow widths). Check layout, console errors, broken links and images, empty states.
- `validate_files` on HTML/JSON files.
- `port_expose` {action: "unexpose", label} when done.

## Publish
- `site_deploy` {action: "deploy", name: "kebab-name", dir: "site"} (asks the user to confirm). Static if the folder has index.html; app if it has a start command or `cmd` is given.
- Secrets: `site_deploy` {action: "set_secret", name, key, from_env | from_file | value}.
- Verify with the deploy result's `check` field or `site_status` {action: "check", name, path}; do not say it is live until that passes.
- Each deploy is a new version with its own preview URL; `site_deploy` {action: "rollback", name, version} switches back. `site_status` {action: "logs", name} for app errors.
- Share the URL as a Markdown link. Keep the source folder; edits redeploy under the same name.

## Small inline visuals
A single chart or diagram in the chat is `render_widget` or `chart_widget` (load `visualize`), not a website.
