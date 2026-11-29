# Arcnave theme sheet

One page that says how the Arcnave desktop app looks. Owner, 2026-11-29: "arcnave ku nu thani design theme brand
sheet ethume ila, atha scattered ah iruku, ovoru screen um athaum inline kondu va", and "theme perplexity mari light
green than". To see it, open `sheet.html` in this folder (served at `/brand/sheet.html`). It is drawn from the real CSS.

## Where the look lives

| Layer | File | What it holds | Who edits it |
|---|---|---|---|
| Brand base | `brand/tokens.css` | The locked ArcNave brand: logo colours, type scale, radius scale, spacing, tints, chart colours | Nobody. It is copied verbatim from the owner's brand repo |
| **App theme** | `harness/theme.css` | The app's choices: surfaces, text, accent, font, motion, layout, shared page patterns | **Edit here only** |
| Screens | `harness/harness.css`, `comet.css`, `premium.css`, `parity.css`, `browserpane.css`, `composer-tidy.css` (and `deck-preview.css`, loaded on first use) | Layout of each screen | Layout only. No `:root` token blocks and no raw font sizes or corner radii |

Before 2026-11-29 the colours were set in five places (tokens.css, then two passes in comet.css, a Claude pass and a
Perplexity pass in harness.css), and the screens used 20 different font sizes and 22 corner radii. Now the tokens are
in one file, and the screens use the brand scales.

## Colour (light)

Source: pixel samples from the Perplexity Windows app (2026-11-01). Values changed on purpose (contrast is the WCAG 2.2
relative-luminance ratio):

- muted: Perplexity's #808A89 gives 3.45:1 on the canvas, and WCAG AA needs 4.5:1. Arcnave uses #62706F (5.0:1).
- placeholder: #808A89 was 3.45:1; placeholder text is text (SC 1.4.3), so it is #677271 (4.97:1 on white, 4.83 on
  the canvas, 4.56 on the side bar). 2026-11-29 audit.
- field (input borders, the off switch): #A9B4B2 was 2.07:1; SC 1.4.11 needs 3:1, so it is #818F8B (3.27 on the
  canvas, 3.09 on the side bar). 2026-11-29 audit.
- the greys take the canvas's green cast, so the side bar and cards read light green.

| Token | Value | Use |
|---|---|---|
| `--color-bg`, `--color-canvas` | `#FAFCFB` | the main sheet |
| `--color-raised`, `--color-surface` | `#FFFFFF` | cards in chat, menus, dialogs, composer |
| `--color-sidebar`, `--color-soft` | `#F2F6F4` | side bar, cards on full pages |
| `--color-text` | `#0B1F22` | text (16.5:1) |
| `--color-text-2` | `#4A595E` | secondary text (7.1:1) |
| `--color-muted` | `#62706F` | hints and descriptions (5.0:1) |
| `--color-placeholder` | `#677271` | placeholder text (4.97:1) |
| `--color-line` / `--color-line-strong` | `#E3E5E4` / `#D3D9D7` | borders, dividers (decorative; not for input borders) |
| `--color-field` | `#818F8B` | input borders and the off switch (3.27:1) |
| `--color-brand`, `--color-link`, `--color-focus` | `#1D787D` teal | accent: links, focus ring, switches that are on, selected rows |
| `--focus-ring` | `2px solid var(--color-focus)` | the one keyboard focus ring (5.2:1). Inside a clipped list a control sets `--focus-offset: -2px` |
| `--color-on-brand` | `#FFFFFF` | text or a tick on a teal fill (5.2:1) |
| `--color-selected` | teal at 11% | the selected row in lists and the side bar |
| `--color-primary` | `#232323` | main buttons, the send button |
| `--c-bubble` | `#EEF4F1` | the user's message |
| logo (`--color-logo-*`, tokens.css) | leaf green `#2E8B63` | the logo only. It is never used as an accent |

Dark: the surfaces are neutral (`#1B1B1B` / `#242424` / `#161616`), and the accent is a lighter teal `#3FB4BF`
(7:1). Perplexity's dark mode was never sampled. The aliases point at one value: `--color-canvas` is `--color-bg`,
`--color-surface` is `--color-raised`; `--color-soft` stays `#202020` (cards on full pages sit a step above the sheet,
where the side bar `#161616` sits below it). Text on a teal fill is `--color-on-brand` `#0B1F22` (6.89:1; white was
2.47:1), the field border is white at 38% (3.56:1; 30% was 2.69:1), and the composer's focus ring is the teal at 80%
(4.53:1; white at 24% was 2.2:1).

Focus: one ring for every control, `--focus-ring`, never the same as hover (a menu row on focus has the hover fill and
the ring). Under Windows contrast themes (`forced-colors: active`) the focus ring, buttons, selected rows and switches
use the system colours (end of theme.css).

Status colours (ok, warn, error, info) and the file-type tints come from tokens.css. A status colour always comes with
an icon and a word.

## Type

2026-11-29 (owner: "fonts ... too plain", "elame stock mari iruku"): Inter was replaced, because it is the default
face of most apps. The owner compared four pairs on one answer (`brand/font-options-20261129.jpg`) and chose
**Figtree** for the UI and answers and **Bricolage Grotesque** for display: the greeting, page and dialog titles,
headings in answers (`--font-display`). Tamil is Noto Sans Tamil as 'Arcnave Tamil' at size-adjust 92 % so it matches
Figtree. All SIL OFL, self-hosted in `brand/fonts`, registered in `harness/theme.css`. Answers can still use the brand
serif (Source Serif 4) when Settings > Answer font is set to Classic. How answers look (takeaway card, highlighter on
short key words, step badges, emoji) and the message box's calm focus are in `harness/look.css`, loaded last.

| Token | Size | Use |
|---|---|---|
| `--text-micro` | 11 | counters, badges (Arcnave's only addition to the scale) |
| `--text-caption` | 12 | captions, timestamps |
| `--text-label` | 13 | descriptions under a name, chips, small buttons |
| `--text-ui` | 14 | names, menu items, buttons, section headings on pages |
| `--text-body` | 15 | body text in dialogs |
| `--text-answer` | 16.5 | answers |
| `--text-h3` | 17 | Settings headings |
| `--text-h2` | 21 | dialog titles |
| `--text-h1` | 26 | page titles (Customize, Projects…) |
| `--text-greeting` | 30 | the new-chat greeting |

Four display sizes are kept as they are on purpose: the landing hero (44 px, and 31 px in the narrow layout), the page
title on phones (23 px), and the 5 px text inside file thumbnails.

## Corner radius

From the brand: `--radius-check` 5, `--radius-badge` 6, `--radius-btn-sm` 7, `--radius-control` 8 (buttons, inputs),
`--radius-code` 10, `--radius-card` 12 (cards), `--radius-composer-reply` 14, `--radius-dialog` 16,
`--radius-surface-card` 18, `--radius-surface-sheet` 22, `--radius-pill` 999. Large chat surfaces use `--r-*` (10–32)
from theme.css. Radii of 2–4 px are left as they are (hairlines, scrollbars).

## Spacing and page patterns

- Spacing: `--space-1` 4 … `--space-7` 32, from the brand.
- A full page (Customize, Projects, Artifacts, Scheduled) has a title (`--text-h1`), then sections. Sections are
  32 px apart, and a heading sits 12 px above its content. When a heading has an action, it goes on the right of the
  heading row (`.pg-sec-row`).
- Cards come in a two-column grid with 10 px gaps. Each card has a tile, a name and one line of description.
- An empty section shows one full-width quiet box with a dashed border. It never squeezes into the first column.
- In Settings, each row has an icon tile, then the name and one line of help, then the control on the right. The
  switch and the `…` menu sit on that one line.

## Motion

The owner asked for motion on 2026-11-18. Use `--cm-fast` 120 ms, `--cm-med` 200 ms and `--cm-slow` 280 ms, with the
`--cm-ease` curve.

How motion turns off, as the code is today:

- **Settings > Reduce motion** (`<html data-motion="reduced">`) stops all of it: every animation and transition in the
  app (harness.css and comet.css `:root[data-motion="reduced"] *`).
- **The OS "reduce motion" setting does not turn the app's motion off.** Since 2026-11-18 the six app-wide blocks in
  harness.css that used to follow it are disabled with `@media not all` (the old query is kept in a comment), so the
  app keeps its motion when the OS asks for less. Only a few small pieces still follow the OS setting on their own:
  the animated logo (brand/logo.css), spinners and skeletons (brand/base.css), the browser-pane dots, the recording
  mic, the image lightbox, and the docked plan card.

Note for whoever changes this: WCAG 2.2 SC 2.3.3 (Animation from Interactions, AAA) and MDN
`prefers-reduced-motion` expect the OS setting to be honoured. Turning those six blocks back on is the owner's call.

## Rules for a change

1. A new colour, size or radius becomes a token in `theme.css` first, and the screen uses `var(--…)`.
2. Text stays at WCAG AA (4.5:1), placeholders too. Check a new colour against `--color-bg` and `--color-soft`.
   Input borders, focus rings and icons that carry meaning need 3:1 (SC 1.4.11). Click targets are at least
   24x24 px (SC 2.5.8). Focus uses `--focus-ring`, never `outline: 0` without a replacement (SC 2.4.7).
3. Check both light and dark before shipping.
4. The method comes from Anthropic's frontend-design skill (`harness/skills/frontend-design/SKILL.md`): line 47, "a
   compact token system with color, type, layout, and principles", and line 67, "Cohesion and consistency are how
   people learn their way around".
