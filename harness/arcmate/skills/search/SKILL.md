---
name: search
description: Web research: quick lookups and multi-source cited research. Load for research questions, fact checks, comparisons or anything needing current facts.
---

# Search

Deferred tools are called through `use_tool` (or an `exec` cell); core tools directly.

## Pick the tool
| Need | Tool |
|---|---|
| one fact, one topic | `web_search` (core) or `search_web` |
| 2-3 phrasings merged + domain filters in one call | `search_web` {query, reformulations[<=2], domains, excluded_domains, limit} |
| read one page / get exact wording | `fetch_url` {url, prompt?, max_length?, cache_enabled?} or `web_fetch` {url, prompt} |
| many entities into a cited table | `research_wide` {entities, fields, hint, name} (load `deep-research`) |
| one hard question, long cited answer | `research_deep` {question, max_queries, fetch_pages} |
| JSON out of a long page or file | `structured_extract` {schema, text or path, instruction} |
| a contested judgment call | `model_council` {question, seats} |
| JS-rendered or logged-in page | load `browser-use`, then `browser_session` |

## Queries
- Write what a person would type: 2-5 meaningful words, one topic per query. No quotes, no `site:`, no OR/AND.
- Start broad; add one constraint at a time only when results are too general.
- Different entities = separate queries (in parallel), never "A vs B" in one.
- Restrict sources with `domains` / `excluded_domains` (search_web) or `allowed_domains` / `blocked_domains` (web_search).
- Time-sensitive: put the year or month in the query ("rust release december 2026").

## Verify before quoting
- A snippet that already states the claim may be cited directly.
- Prices, dates, rules, version numbers, steps: fetch the page first (`fetch_url` with a focused `prompt`).
- `cache_enabled=false` only when the cached page is clearly stale.
- Conflicting sources: say so and give both, newest first.
- Check that results cover every part of the question; search again for the missing part.

## Citing
- Every sentence built on a tool result ends with an inline link: `([Publication](url))`; anchor = source name or descriptive phrase, never "source"/"link" or a raw URL.
- Only URLs that appeared in tool results. Never build or guess a URL.
- No separate references section. In tables, cite inside the cell.
- Before answering, run `check_citations` {answer} on the draft and fix what it reports.

## Short or odd queries
A single word, a name, a brand, a transliterated phrase: search it with the best reading and answer; mention ambiguity after answering. Do not reply with only a clarifying question.
