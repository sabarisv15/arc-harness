---
name: search
description: Web research: quick lookups and multi-source cited research. Load for research questions, fact checks, comparisons or anything needing current facts.
---

# Search

- Quick lookups: one `web_search` (2-5 word query), then `web_fetch` the best hit before quoting a number, date or rule.
- Reformulations: run 2-3 phrasings of the same question in parallel (several web_search calls in one step, or one `exec` cell with `Promise.all`).
- Domain filters: pass `allowed_domains` / `blocked_domains` to web_search instead of `site:` syntax.
- Extraction: web_fetch with a focused `prompt` returns only what you need from long pages.
- Every sentence built on a tool result gets an inline markdown link: `[Publication](url)`. Never invent URLs; no separate references section.
- Wide research (many entities, one row each): load the `deep-research` skill.
