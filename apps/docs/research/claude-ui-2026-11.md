# Claude.ai UI as measured on 2026-11-07 (reference for the Arcnave harness UI)

Read live from claude.ai in the owner's Chrome (signed in, Max plan), computed styles via DevTools JS; read only, no
message sent. Values are the computed ones at 1280 x 678. Arcnave keeps its own logo and green accent; no Anthropic
marks, fonts or the clay colour are copied. Fonts: Claude uses its own "anthropic-sans" / "anthropic-serif"; Arcnave
keeps Onest / Source Serif 4.

## Colours (light)
- Main area `#ffffff`; sidebar `#fafafa` with `1px solid rgba(0,0,0,.10)` on its right; neutral greys, no warm paper.
- Text `rgba(0,0,0,.9)`; secondary `rgba(0,0,0,.6)`; footnote `rgba(0,0,0,.467)`; hairlines `rgba(0,0,0,.08)`.
- Active sidebar row `rgba(0,0,0,.10)` (the current page, e.g. "New" on /new).
- Theme is `data-color-version="v2" data-theme="claude"`; dark uses gray-800..900 surfaces.

## Type
- UI sans 14px / 21px, weight 435 for rows, buttons and the title; section labels 12px / 20px weight 520 at .6.
- Greeting: serif 31.2px / 37.44px weight 360, "Back at it, Preethi", the mark on its left.
- Answer: serif 15px / 21px, paragraphs `margin-top: .75em` (11.25px); headings are bold serif at 15px (weight 600).
  Lists padded 30px, li padding-left 7.5px. Answer column 736px wide (+ 56px right padding).
- Composer text sans 15px / 21px; footer note 13px / 17px at .6 ("Claude is AI and can make mistakes.").

## Layout
- Sidebar 288px: top row = sidebar toggle + wordmark + mode switch; nav rows New / Search / Projects / Artifacts /
  Scheduled / Customize (32px rows, radius 8, padding 0 2px, icon + label); "Pinned" and "Recents" headers are
  collapsible 12px labels (padding 16 4 4 10); footer = avatar initial + name · plan + chevron, and a device icon.
- Chat header 45px, hairline under it; left: title button with a chevron (28px, radius 8, padding 0 12px); right:
  panel icon and "Share" (28px, radius 8, padding 0 9px). Ghost (incognito) icon top right on the home page.
- Home: greeting centred, then the composer (656px, radius 14px = `--cds-radius-composer` .875rem, padding 8px,
  white, shadow `0 4px 20px rgba(0,0,0,.075), 0 0 0 1px rgba(0,0,0,.12)`); inside: text, then a row with + (28px)
  on the left and mic / voice on the right. Under the box, outside it: "Project ▾" on the left, "Opus 5.5 Medium"
  model chip and an "Auto" toggle on the right (28px chips, 14px weight 435).
- Chat composer: ONE line (44px high, 768px wide, same radius/shadow), placeholder "Reply", a ↵ icon on the right.
  Its tools sit in a row UNDER the box: + , mic, voice ▾ on the left; the disclaimer centred; model + "Auto" right.
- Scroll-to-bottom: 36px round button, `rgba(255,255,255,.8)` + 0.5px hairline + `--cds-shadow-md`, centred over
  the composer.
- Thinking: one grey line with the latest summary and a chevron (15px sans, radius 8 hit area, padding 3.5px 6px).
  Open: a 12px-radius hairline box (padding 8px 12px): "Thought for 6s" 13px at .6, then each summary line 14px at .6.
- User image attachment: right aligned card, radius 10px. Answer actions under the last answer, always visible:
  copy, read aloud, thumbs up, thumbs down, retry (small icon buttons, no label).

## Motion (the `cds` system)
- Durations: fast 60ms, snap 120ms, base 200ms, sheet 300ms, slow 450ms.
- Easings: out `cubic-bezier(.165,.84,.44,1)`; snap `cubic-bezier(.32,.72,0,1)`; overshoot `cubic-bezier(.34,1.3,.64,1)`;
  colour/shadow transitions `.2s cubic-bezier(.4,0,.2,1)`; buttons' focus ring `box-shadow .06s`.
- Message actions reveal: in .12s after .1s delay, out 60ms, snap ease, origin top.
- Keyframes: reveal-in `opacity 0, translateY(4px)` -> none; morph-in `translateY(3px)`; chip-in `opacity 0, blur(2px),
  scale(.8)`; slide-in-end `translateX(12px)`; grid-rows-in `0fr` -> `1fr` (expand); streamed text graphemes
  `opacity 0, blur(6px)` -> clear; timeline-block-enter `opacity 0, blur(4px), translateY(5px) scale(.9)` (30%) -> clear;
  attachment-out `opacity 0, scale(.5)`; working dot: halo `scale(1.5)` at .3 opacity, dot-pulse .2857 -> 1;
  shimmer text: a moving band (background-position 83% -> 17%) with `cubic-bezier(.714,.121,.211,.888)`;
  skeleton breathe 1 -> .6.
- Shadows: sm `0 1px 2px #0b0b0b0f, 0 2px 8px #0b0b0b14`; md `0 2px 4px #0b0b0b12, 0 6px 16px #0b0b0b14`;
  lg `0 4px 8px #0b0b0b14, 0 12px 28px -2px #0b0b0b14`; popover `0 8px 24px #0000001f, 0 2px 6px #00000014`.
- Radii: xs 6px, sm 7px, base 8px, lg 10px, composer 14px.

## More measurements (same session)
- User message: right aligned bubble, background `hsl(0 0% 4.3% / .05)` (= rgba(11,11,11,.05)), radius 12px, padding
  12px 16px, max-width 85%, sans 15px / 21px. On hover a row under it, right aligned: "14 hours ago" (grey), retry,
  edit, copy icons.
- Tool steps: a grey line "Searched the web ›" (15px at .6). Open: a 12px-radius hairline box; each step is a row
  (grey verb + dark detail + chevron) with a hairline between rows; rows ~37px.
- Citations: inline pills after the sentence, 12px / 17px text at .6, background `#f9f9f9`, 0.5px hairline, fully
  round, padding 0 6px, 18px high, max-width 180px; colour/background transition .15s.
- Menus: white, radius 14px, ring `0 0 0 1px rgba(0,0,0,.08)` + `0 8px 24px rgba(0,0,0,.12), 0 2px 6px rgba(0,0,0,.08)`;
  items 28px high, radius 8, padding 4px 10px, 14px weight 435, 20px icon; hover `rgba(0,0,0,.1)`; separator 1px
  `rgba(0,0,0,.1)`; shortcut hints right aligned (Ctrl+U); submenus with a chevron.
- `+` menu items: Upload or add files, Skills ›, Connectors ›, Design system ›, Add plugins, | Research.
- Grey scale (`--cds-hsl-gray-*`): 0 #fff, 20 #f9f9f9, 40 #f3f3f3, 50 #efefef, 80 #e6e6e6, 100 #e0e0e0, 200 #c2c2c2,
  350 #959595, 650 #444, 700 #383838, 750 #2c2c2c, 800 #202020, 810 #1e1e1e, 850 #151515, 870 #111, 890 #0d0d0d, 900 #0b0b0b.
- Dark mode mapping (from the theme rule, not switched on the owner's account): bg-000 #202020, bg-100 #151515,
  bg-200 #111, text-000/100 #f9f9f9, text-200/300 #c2c2c2, text-400/500 #959595, borders gray-100 (#e0e0e0) at low alpha.
  Light: bg-000 #fff, bg-100 #f9f9f9, bg-200 #f3f3f3.
- Not observed (would need sending a message): the live streaming state. From the stylesheet: streamed graphemes
  fade in from `blur(6px)`; a "working dot" with a halo pulse; shimmer band on status text.
