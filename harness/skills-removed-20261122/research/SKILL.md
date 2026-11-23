---
name: research
description: Answers a question from several local documents (uploaded PDFs, notes and text files under /work/docs) by searching all of them in one batch, reading only the matching pages, and writing a cited report with [file p.N] citations, gaps and a source list; fans out over many items with wide_research. Use this skill whenever the user asks to research, compare, summarise across, or find evidence in their documents, or asks a question that needs more than one source, even if they do not say research. Do not use for solving a single MCQ or numerical problem; use neet-solver instead.
compatibility: python3; ArcNave tools glob, grep, read, view_pages and wide_research
---
# research

Gather evidence from the user's documents in one batched search, then write a cited report.

## Steps
- [ ] List the sources with `glob` and the pattern `docs/*/*` (original files) and `docs/*/pages/*.md` (text). Each uploaded file has a folder `/work/docs/<id>/` holding the original file and one text file per PDF page, `pages/NNN.md`, numbered from 001.
- [ ] Write one Python script, `/work/search.py`, that searches every page file for all your key terms at once (include synonyms, and Tamil and English forms where relevant) and prints `file:page: snippet`, about 60 lines at most so the hit list stays readable. Revise the term list at most twice.
- [ ] Read the pages the hits point to, with `read` and offset/limit. For figures, tables, scans, or pages whose text looks broken, call `view_pages` on the original PDF with just those page numbers.
- [ ] For many separate items (companies, chapters, products), call `wide_research(items, question)` and then read `/work/wide/item_NN.md`.
- [ ] Write `/work/report.md` with these sections: `## Summary` (about 5 lines), `## Findings` (each claim followed by a citation such as `[budget.pdf p.4]`), `## Gaps and uncertainties`, `## Sources`.
- [ ] Give the answer in chat with the report path.

## Gotchas
- The built-in `grep` tool returns at most 100 hits per call and searches one pattern at a time; the script avoids both limits.
- `p.N` is the PDF page number from the `NNN.md` file name. The number printed on the paper can differ, so mention a printed page only if you saw it on the page.
- Page text from ingestion can miss table rows or garble Tamil and scanned pages. When a number or a quote matters, confirm it on the page with `view_pages`.
- `view_pages` reads at most 8 pages per call, one vision request per page, so send only the pages the search pointed to.
- `wide_research` keeps only the first items, up to twice the subagent allowance of the current effort, and drops the rest without a warning; at light effort it returns an error. Split long lists, or research the items one by one.
- Never state what a document says without a hit or a page you read. When the documents do not cover a point, put it under Gaps instead of answering from memory. When Web is off, nothing outside /work can be fetched.

## Verify
1. List Findings lines that have no citation:
   `python3 -c "import re;s=open('/work/report.md',encoding='utf-8').read();f=s.split('## Findings',1)[-1].split('\n## ',1)[0];print([l for l in f.splitlines() if l.strip() and not l.startswith('#') and not re.search(r'\[[^\]]+ p\.\d+',l)])"`
   A pass prints `[]`.
2. Spot-check one or two citations against the cited page text.
3. If a check fails, add the missing citation, or move the claim to Gaps, and re-run the check. Stop after 2 fix rounds.
