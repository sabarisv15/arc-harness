---
name: webapp-testing
description: Toolkit for interacting with and testing local web applications using Playwright. Supports verifying frontend functionality, debugging UI behavior, capturing browser screenshots, and viewing browser logs.
license: Complete terms in LICENSE.txt
---

# Web Application Testing

To test local web applications, prefer the pre-installed fast verifier (`page_probe.js` shown in `<environment>` when available) or reuse whichever Playwright runtime (Python or Node.js) and Chromium binary are ALREADY installed before installing anything.

## Fastest Path (1-Command Verification, ~6–15s)

If `<environment>` lists a pre-installed `page_probe.js` verifier, run it directly instead of writing a custom Playwright `.js`/`.mjs` script:
```bash
node <page_probe_path> index.html --out shot.png --wait 2000 [--eval "<js>"] [--click "Label:alt.png"]
```
- It pre-checks inline `<script>` JS syntax in <50ms before launching Chromium, serves the directory on an ephemeral loopback port (`0`), launches headless Chromium with WebGL SwiftShader flags, reports `page_errors`, `console_errors`, `console_warnings`, `console_logs`, `failed_requests`, and `png.blank_viewport` pixel diagnostics, saves `shot.png` (plus any `--click "Label:out.png"` captures), and exits cleanly.
- Pass `--eval "<js>"` when debugging runtime state (DOM/WebGL/camera/app state) instead of writing custom Playwright debug scripts.
- Immediately inspect `shot.png` with `read` to verify layout, contrast, framing, and rendering before fixing defects.

## Quick Environment Check (Fallback When No Pre-Installed Verifier Is Listed)

Avoid wasting time running `pip install playwright` or downloading Chromium if Playwright or a browser binary is already present:
```bash
node -e "require('playwright'); console.log('node-pw:ok')" 2>/dev/null || python3 -c "import playwright; print('py-pw:ok')" 2>/dev/null
which chromium chromium-browser google-chrome 2>/dev/null; find /opt /usr "$HOME/.cache" "$PLAYWRIGHT_BROWSERS_PATH" -maxdepth 4 \( -name chrome -o -name chromium \) -type f 2>/dev/null | head -n 5
```
- If Node.js `playwright` is installed, prefer a short Node script (`node verify.js`) using an existing Chromium `executablePath` (if found) rather than installing Python Playwright.
- For pages using Canvas, WebGL, shaders, or animations in headless Linux, launch Chromium with:
  `["--no-sandbox", "--use-gl=angle", "--use-angle=swiftshader", "--enable-webgl", "--ignore-gpu-blocklist"]`
- Always capture console errors (`page.on('console', ...)`), uncaught exceptions (`page.on('pageerror', ...)`), failed requests, AND take screenshots to visually inspect with `read` — checking layout, framing, contrast, camera/geometry orientation, and interactive controls.

## Fast-Fail Verification Discipline

Keep browser verification runs fast (~5–15s) so you always have time to inspect screenshots, fix defects, and re-verify:
- **Syntax-check JS first** (takes <0.2s): before launching Chromium, extract inline `<script>` blocks (or check `.js`/`.mjs` files) with `node --check` to catch syntax errors immediately.
- **Serve local files over HTTP on an ephemeral port (`0`)**, e.g. `server.listen(0, '127.0.0.1')` and read `server.address().port` — never hardcode a fixed port like `8765` (causes `EADDRINUSE`) and prefer `http://127.0.0.1:<port>/` over `file://` for ES modules/fetch.
- **Fail fast on errors**: set short timeouts (`10000`–`15000` ms, not `60000` ms) for navigation, readiness, and clicks, and exit immediately if `pageerror` fires instead of waiting out a long `waitForFunction` timeout.
- **Keep software-rendered screenshots lean**: under headless software WebGL (SwiftShader), use a compact viewport (`960×600` or `800×600`, `deviceScaleFactor: 1`) and capture 1–2 key screenshots with brief settles (`500`–`1000` ms) rather than 6–10 high-res captures that stall CPU rendering.
- **Inspect with `read` and fix**: open the captured PNG with `read` to catch visual bugs (blank screen, wrong camera angle, overlapping HUD, clipped text), patch the code, and re-run a quick check.

**Helper Scripts Available**:
- `scripts/with_server.py` - Manages server lifecycle (supports multiple servers)

**Always run scripts with `--help` first** to see usage. DO NOT read the source until you try running the script first and find that a customized solution is abslutely necessary. These scripts can be very large and thus pollute your context window. They exist to be called directly as black-box scripts rather than ingested into your context window.

## Decision Tree: Choosing Your Approach

```
User task → Is it static HTML?
    ├─ Yes → Read HTML file directly to identify selectors
    │         ├─ Success → Write Playwright script using selectors
    │         └─ Fails/Incomplete → Treat as dynamic (below)
    │
    └─ No (dynamic webapp) → Is the server already running?
        ├─ No → Run: python scripts/with_server.py --help
        │        Then use the helper + write simplified Playwright script
        │
        └─ Yes → Reconnaissance-then-action:
            1. Navigate and wait for networkidle
            2. Take screenshot or inspect DOM
            3. Identify selectors from rendered state
            4. Execute actions with discovered selectors
```

## Example: Using with_server.py

To start a server, run `--help` first, then use the helper:

**Single server:**
```bash
python scripts/with_server.py --server "npm run dev" --port 5173 -- python your_automation.py
```

**Multiple servers (e.g., backend + frontend):**
```bash
python scripts/with_server.py \
  --server "cd backend && python server.py" --port 3000 \
  --server "cd frontend && npm run dev" --port 5173 \
  -- python your_automation.py
```

To create an automation script, include only Playwright logic (servers are managed automatically):
```python
from playwright.sync_api import sync_playwright

with sync_playwright() as p:
    browser = p.chromium.launch(headless=True) # Always launch chromium in headless mode
    page = browser.new_page()
    page.goto('http://localhost:5173') # Server already running and ready
    page.wait_for_load_state('networkidle') # CRITICAL: Wait for JS to execute
    # ... your automation logic
    browser.close()
```

## Reconnaissance-Then-Action Pattern

1. **Inspect rendered DOM**:
   ```python
   page.screenshot(path='/tmp/inspect.png', full_page=True)
   content = page.content()
   page.locator('button').all()
   ```

2. **Identify selectors** from inspection results

3. **Execute actions** using discovered selectors

## Common Pitfall

❌ **Don't** inspect the DOM before waiting for `networkidle` on dynamic apps
✅ **Do** wait for `page.wait_for_load_state('networkidle')` before inspection

## Best Practices

- **Use bundled scripts as black boxes** - To accomplish a task, consider whether one of the scripts available in `scripts/` can help. These scripts handle common, complex workflows reliably without cluttering the context window. Use `--help` to see usage, then invoke directly. 
- Use `sync_playwright()` for synchronous scripts
- Always close the browser when done
- Use descriptive selectors: `text=`, `role=`, CSS selectors, or IDs
- Add appropriate waits: `page.wait_for_selector()` or `page.wait_for_timeout()`

## Reference Files

- **examples/** - Examples showing common patterns:
  - `element_discovery.py` - Discovering buttons, links, and inputs on a page
  - `static_html_automation.py` - Using file:// URLs for local HTML
  - `console_logging.py` - Capturing console logs during automation