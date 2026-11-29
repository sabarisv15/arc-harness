---
name: page-design
description: Load before writing any new HTML page or restyling one - a web page, game, interactive tool, canvas animation, three.js 3D scene, chart page or landing page. Sets the design direction and the rules a page must follow to run in Arcnave's page panel.
metadata:
  arcnave-depends: frontend-design
---

# Page design

Use this for a new page, or for a restyle the user asked for. An edit to an existing page keeps its look, its colours
and its theme code; only the panel rules below apply to it.

## 1. Decide the look before writing

- Follow the frontend-design skill (it loads with this one) for the look: a direction taken from the subject, deliberate
  typography, a palette as CSS variables, one orchestrated moment of motion. The user's words, and any colours or
  fonts the user or the project names, come first.
- Match the effort to the ask: a quick demo gets a clean page; a showcase, game or scene gets a real design pass,
  controls and labels included (they are part of the design, not browser defaults).

## 2. Rules the page must follow (Arcnave's panel)

The page runs in the app's side panel inside a locked frame (scripts only, no same-origin) with a strict content
policy. Break these and the page fails without a visible error.

- **One file.** All CSS and JS inline; images as `data:` URIs or drawn with canvas/SVG. No other files, no `fetch`,
  XHR or WebSocket to any host, no iframes, no remote images.
- **Libraries.** With Web off, the only library that loads is three.js from
  `https://cdn.jsdelivr.net/npm/three@0.170.0/` (`build/three.module.js`, addons under `examples/jsm/`), through an
  import map; the app serves it from this computer. With Web on, scripts may also come from cdnjs.cloudflare.com,
  cdn.jsdelivr.net/npm/, unpkg.com, cdn.tailwindcss.com and code.jquery.com, pinned to an exact version (`react@18.3.1`,
  never `react`, `react@18` or `@latest`).
- **Fonts.** With Web on, take the typefaces from Google Fonts (headings, labels and controls included), chosen as
  frontend-design says, rather than leaving the page in system fonts; every typeface you name needs its stylesheet
  in the head:
  `<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Name:wght@400;700&display=swap">`.
  No other font host loads, and a face named without that link shows as its fallback. Give every face a fallback
  stack, because with Web off the fallback is what shows.
- **Storage throws.** `localStorage`, `sessionStorage` and IndexedDB are not available in the frame: touching them
  throws. Keep state in memory, or wrap every access in try/catch and work without it.
- **No browser dialogs or popups.** `alert`, `confirm` and `prompt` do nothing; build confirmations into the page.
  Use plain links, not `window.open`. Handle form submit in script with `preventDefault()`. A link cannot download a
  file.
- **Sound and fullscreen need a click.** Start audio, fullscreen or pointer lock from a user click or key, and catch
  failures; show a short hint such as "Click for sound".
- **Title.** A `<title>` of two to four words naming the page.
- **Theme.** Define every colour as a CSS variable on `:root`, redefine them under
  `@media (prefers-color-scheme: dark)` (or commit to one look on purpose), and give `body` an explicit background.
- **Size and layout.** It must work at 400px wide and in the panel beside the chat, with no sideways page scroll: a
  side gutter of at least 16px, flex/grid rows that wrap, wide tables or code in their own `overflow-x: auto` box. A
  full-screen canvas or scene uses `html, body { height: 100%; margin: 0 }` and resizes with the window (three.js:
  update the camera aspect and `renderer.setSize` on resize; cap `setPixelRatio` at `Math.min(devicePixelRatio, 2)`).
- **Ready at load.** Everything meant to be seen is there when the page opens, nothing waits for a scroll; a tool
  opens in a working state with example data that is marked as an example.
- Keep the file under 16 MB.

## 3. Write it, check once, no loops

- Write the whole page in one `write` call.
- The page runs in the app's panel, not in the sandbox. Do not try to open it in bash (there is no browser there, and
  the sandbox cannot reach the CDNs), and do not retry variations of a check.
- If a page-checking tool is in your tools, look at most once, fix once, and stop.
- When the page throws an error in the panel, the app sends that error with the user's next message; fix it then.

## 4. The reply

The user sees the page in the panel, so do not describe what it shows. Reply with at most one plain sentence about
the page, then the controls only if they are not obvious (keys, a click for sound). Do not say the page works unless
you saw it run, and do not explain where or how pages run.
