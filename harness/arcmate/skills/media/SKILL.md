---
name: media
description: Generate images, speech audio or video through a configured media backend. Load for image or audio requests.
---

# Media: images, speech, video

## Generate
- `generate_media` {kind: "image" | "speech" | "video", prompt, path}. It is off unless a media endpoint is configured; if it says so, tell the user plainly and offer an alternative (SVG/HTML graphic via `render_widget`, or a chart).
- Always set `path` (e.g. `media/hero.png`).

## Image prompts
One paragraph: subject, setting, composition and framing, lighting, style/medium, palette, mood; aspect ratio; "no text" unless text is needed (exact text in quotes, short). Ads: product clearly visible, brand colors, one message, room for the headline. Variants: change one thing at a time; name files `v1`, `v2`.

## Speech / audio briefings
Write the script first (spoken style, short sentences, numbers as spoken), ~150 words per minute; then `generate_media` {kind: "speech", prompt: script, path: "audio/brief.mp3"}.

## Check before sharing
- `validate_files` on every output (catches empty or truncated files).
- Look at images yourself with `read`; regenerate if anatomy, text or product is wrong.
- Share with `share_file` (or `send_files` for a set); keep good ones with `asset_save` for reuse (`asset_search`).

## Editing an existing image
Describe the change precisely ("replace the sky with a sunset, keep the person unchanged"), keep the original, write to a new path.
