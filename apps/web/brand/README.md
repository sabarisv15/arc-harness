# ArcNave Edu brand layer (copied, not linked)

Copied on **2026-10-21** from the owner's locked brand system. Nothing under `D:\arcnave-tech` was edited; files were only read and copied.
Brand rules: boards in `D:\arcnave-tech\arcnave-frontend\docs\brand\` (README index), decision `D:\arcnave-tech\docs\decisions\0057-app-surfaces-and-chart-colours-from-the-brand-sheet.md`.

| File here | Source | Change |
|---|---|---|
| `tokens.css` | `arcnave-frontend/src/brand/tokens.css` | none (verbatim; light on `:root`, dark on `:root[data-theme="dark"]`) |
| `logo.css` | `arcnave-frontend/src/brand/logo/logo.css` | none (AI-state keyframes, reduced motion) |
| `wordmark.svg`, `wordmark-ta.svg`, `logo.svg` | `src/brand/wordmark.svg`, `wordmark-ta.svg`, `logo/logo.svg` | none |
| `js/wordmark-data.js` | `src/brand/wordmarkMarkup.ts` | TS types stripped |
| `js/ai-state-data.js` | `src/brand/logo/aiStateMarkup.ts` | TS types stripped |
| `js/icon-data.js` | `lucide-react` 0.468.0 (ISC), read from a local `node_modules` | only the icons the UI uses, as JSON nodes |
| `js/brand.js` | ports of `Wordmark.tsx`, `logo/Logo.tsx`, `logo/AiStateMark.tsx`, `icons.tsx`, `motion.ts` | React -> plain JS, same geometry and rules |
| `fonts/{onest,noto-sans-tamil,noto-serif-tamil,jetbrains-mono}-*.woff2` | `@fontsource-variable/*` 5.3.x via `npm pack` (OFL), 2026-10-21 | none |
| `fonts/source-serif-4-latin-wght-*.woff2` | `@fontsource-variable/source-serif-4` 5.3.0 (OFL), local `node_modules` of `D:\arcnave-tech-main\...\arcnave-frontend` (the owner's other checkout; `D:\arcnave-tech\arcnave-frontend` has no `node_modules`) | none |
| `base.css`, `js/theme.js`, `fonts.css` | written here | Edu-only: component classes `an-*` built from the tokens, theme switch, @font-face |

Fonts: all five brand families are vendored (Source Serif 4 from a local node_modules; Onest, Noto Sans Tamil, Noto Serif Tamil, JetBrains Mono via `npm pack` on 2026-10-21 with the owner's OK); details in `fonts/FONTS_NEEDED.md`. System fonts remain the fallback in `base.css`.

## Use
```html
<link rel="stylesheet" href="/brand/tokens.css"><link rel="stylesheet" href="/brand/fonts.css">
<link rel="stylesheet" href="/brand/logo.css"><link rel="stylesheet" href="/brand/base.css">
<script type="module">
  import "/brand/js/theme.js";                       // sets <html data-theme> from localStorage / OS
  import { wordmark, logo, aiMark, icon, hydrateIcons } from "/brand/js/brand.js";
  el.append(wordmark("both", 150));                 // "en" | "ta" | "both"
  el.append(icon("send", { size: 18 }));            // Lucide, 1.75 stroke; active:true adds the sky seed
  const m = aiMark("searching", { size: 32 }); el.append(m.el); m.set("writing");   // 9 states
</script>
```
Rules kept from the boards: wordmark always lowercase and drawn, never typed; no animation in the app shell (motion only for logo, AI states, splash, sign-in);
reduced motion (OS or `<html data-motion="reduced">`) shows the still logo only; marigold/terracotta tints only for tiles, never chrome.
