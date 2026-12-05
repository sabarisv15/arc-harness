---
name: media-and-voice
description: Generate images, speech and short videos; transcribe audio; look at PDF pages and slides. Load for media, voice or document-visual requests.
---

# Media and voice

- `media_generate kind=image|tts|video prompt out`: providers come from `extensions.media_desktop.providers` (openai-compatible, command adapter, or local engines). Video: `prompt` scenes separated by `|`, optional `narration`, or `images` to animate.
- `speech`: transcribe (input audio file), speak (text to an audio file), reply (transcribe, then you answer, then speak). `endpoints` lists the HTTP voice API for phone clients.
- `doc_render path pages`: PDF/PPTX/DOCX pages as images when you can see images, text otherwise. Use it to check layouts of files you produce before sharing them.
- Image prompts: subject, style, composition, and any text to render in quotes.
