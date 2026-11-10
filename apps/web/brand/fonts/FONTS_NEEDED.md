# Brand fonts: status (updated 2026-10-21)

All five brand families are now vendored here (SIL OFL, licences next to the files). Nothing is loaded from the internet at run time.

| Role | Family | Package / version (npm, files copied unchanged) | Files here |
|---|---|---|---|
| UI text | Onest Variable | `@fontsource-variable/onest` 5.3.1 | `onest-latin-wght-normal.woff2` |
| Tamil UI | Noto Sans Tamil Variable | `@fontsource-variable/noto-sans-tamil` 5.3.0 | `noto-sans-tamil-{tamil,latin}-wght-normal.woff2` |
| Tamil answers | Noto Serif Tamil Variable | `@fontsource-variable/noto-serif-tamil` 5.3.0 | `noto-serif-tamil-{tamil,latin}-wght-normal.woff2` |
| Answers (English) | Source Serif 4 Variable | `@fontsource-variable/source-serif-4` 5.3.0 (from a local node_modules) | `source-serif-4-latin-wght-{normal,italic}.woff2` |
| Code | JetBrains Mono Variable | `@fontsource-variable/jetbrains-mono` 5.3.0 | `jetbrains-mono-latin-wght-normal.woff2` |

Download: done on 2026-10-21 with the owner's OK. `npm pack` of the four packages above into a scratch folder, extracted, only the files listed copied, `@font-face` blocks appended to `../fonts.css` (unicode-range kept, `url()` changed to `./fonts/...`). About 0.35 MB in total.
Not shipped (not needed for en/ta school use): latin-ext, cyrillic, greek, vietnamese subsets, Onest symbols/math, italic of the Tamil faces. Latin-ext characters fall back to the system font.
`base.css` still lists system fonts after the brand families (Segoe UI, Nirmala UI, Latha, Tamil Sangam MN ...) as the fallback.
