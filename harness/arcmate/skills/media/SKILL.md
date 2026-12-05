---
name: media
description: Generate images, speech audio or video through the configured media providers. Load for image, audio or video requests.
---

# Media: images, speech, video

## Generate
- Image: `media_generate` {kind: "image", prompt, out: "media/hero.png", width, height}.
- Speech file: `media_generate` {kind: "tts", prompt: script, voice, out: "audio/brief.mp3"} or `speech` {action: "speak", text, out}.
- Transcribe: `speech` {action: "transcribe", input: "call.m4a"}. Voice reply to the user: `speech` {action: "reply", text}.
- Video: `media_generate` {kind: "video", prompt: "scene 1 | scene 2 | scene 3", narration, out: "media/clip.mp4"}, or `images` [..] with `seconds_per_image` to animate stills.
- Always set `out`. If no provider is configured the tool says so: tell the user plainly and offer an alternative (SVG/HTML graphic via `render_widget`, or a chart).

## Image prompts
One paragraph: subject, setting, composition and framing, lighting, style/medium, palette, mood; aspect ratio; "no text" unless text is needed (exact text in quotes, short). Ads: product clearly visible, brand colors, one message, room for the headline. Variants: change one thing at a time; name files `v1`, `v2`.

## Speech / audio briefings
Write the script first (spoken style, short sentences, numbers as spoken), ~150 words per minute; then generate.

## Check before sharing
- `validate_files` on every output (catches empty or truncated files).
- Look at images yourself with `read`; regenerate if anatomy, text or product is wrong.
- Share with `share_file` (or `send_files` for a set); keep good ones with `asset_save` for reuse (`asset_search`).

## Editing an existing image
Describe the change precisely ("replace the sky with a sunset, keep the person unchanged"), keep the original, write to a new `out` path.
