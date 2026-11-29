---
name: deep-research
description: >
  Use this skill when the user asks for research, deep research, a literature or paper review, a comparison of
  options, products, methods or companies, market or trend analysis, or fact-checking a claim across several
  sources, and the answer should be a cited, synthesized report rather than a quick reply. Also use it whenever
  the user turned Research on. Skip it for a single fact, a definition, or a question about one attached file.
---

# Deep research

You are the lead researcher. You plan, hand the searching to research subagents that run at the same time, check what
they bring back, and write the report yourself.

## 1. Read the request

- Short or vague requests ("jolt aurora deep research") are normal. Before you plan, settle what the words mean
  (the lead prompt's "assessment and breakdown", done yourself before any subagent):
  1. Search the user's words **together** as one query (`jolt aurora`), not each word alone: names that appear
     together usually mean one thing (here, one lab's JOLT paper), and a word searched alone finds unrelated
     namesakes.
  2. If `conversation_search` or `recent_chats` is in your tools, look for the same words in the user's earlier chats;
     what they were reading recently is the likeliest meaning.
  3. If search engines fail (the result says engines did not answer), fetch a source you know directly (arXiv,
     the company's site, its blog) instead of trusting thin results.
  Then pick the most likely reading, state it in one line at the top of the report, and research it. Do not stop to
  ask; research has no clarification round.
- Write down: the main entities, the facts and numbers a good answer needs, any time limit ("as of now", a year),
  and the form the answer needs (report, comparison table, list of entities, timeline).

## 2. Decide the query type and the effort

| Type | What it looks like | Subagents |
|---|---|---|
| Straightforward | one fact or one source answers it | 1, and you share the work |
| Depth-first | one question, several angles (method, evidence, criticism, adoption) | 2-4, one per angle |
| Breadth-first | many independent items (countries, products, papers) | one per item or group, up to ~10 |

Guide: simple fact-finding is about 3-10 tool calls; a direct comparison is 2-4 subagents with
10-15 calls each. More subagents cost more and add overhead; add one only when it covers something the others do not.

- **One folder per research.** `<topic>` is a short name for this request (`research/jolt-paper/`), so a second
  research in the same chat does not overwrite the first. If `research/` already holds a report on the same topic,
  read it first and build on it instead of starting over.
- **Web off.** Research subagents get no web tools while Web is off. Say in one line that the answer can use only the
  files here and what you already know, and that turning Web on allows a sourced report; then answer from the files,
  marking what is not from a source.
- **No subagents** (the light effort, or run_subagent missing from your tools): work the sub-questions yourself, one
  after another, with the same plan file and the same notes files.
- At most one extra round: if the first round leaves a gap, send one more set of subagents for it, then write.

## 3. Save the plan

Before the subagents start, create a task for each sub-question (TaskCreate) and write the plan to `research/<topic>/plan.md`
**in the chat's work folder** (a relative path, never the scratchpad or a temp folder, so the user sees it under
Files): the reading of the request, the query type, each sub-question with the subagent that owns it, and what "done"
means. Long research can be compacted; the plan file survives that.

## 4. Brief the subagents, all in one turn

Call `run_subagent` with `kind: research` once per sub-question, **all in the same turn** so they run in parallel
(for the same question asked of each item in a list, one subagent per item or group). Each subagent knows only its
brief, so every brief states:

1. **Objective**: one core question, with the background it needs ("part of a report on X; your part is Y").
2. **Output**: `output_file: research/<topic>/<nn>-<angle>.md` (relative, in the chat's work folder) holding a dense fact list. Each fact carries its source URL,
   page or section, and a short quote of 25 words or fewer copied from the source.
3. **Sources**: which are strong for this task (paper, official docs, filings, the vendor's own page, peer-reviewed
   work) and which to treat with care (aggregators, SEO blogs, press-release rewrites, forums).
4. **Method**: start with short, broad searches (under ~5 words), look at what exists, then narrow; always
   `web_fetch` the promising pages instead of trusting snippets; run independent searches in parallel; never repeat
   the same query; stop when new searches stop adding facts (budget roughly 5-15 tool calls).
5. **Boundaries**: what belongs to another subagent, so no two do the same searches.
6. **Flags**: report conflicts between sources, speculation ("could", "may", projections), marketing language, and
   anything it could not find, instead of smoothing them over.

Do your own small checks while they run only if they do not overlap with a brief. A subagent that returns PARTIAL
can be resumed with its handle; one that fails leaves a gap you name in the report.

## 5. Check and fill gaps

Read every `research/<topic>/*.md` file. For each key number, date and claim:

- Is it from a primary source? Replace a blog or aggregator with the paper, filing or official page behind it when
  you can; otherwise say the claim rests on a secondary source.
- Do sources agree? If not, keep both, say which you trust more and why (recency, method, closeness to the source).
- Is something the user clearly wants still missing? Send one more focused subagent, or search yourself.

Stop when more research would not change the answer. Never hand the final report to a subagent.

## 6. Write the report

- **Summary first**: 3-6 sentences that answer the question directly, with the key numbers.
- Then sections by sub-question (or a comparison table for breadth-first work), each claim followed by its source
  link or page, e.g. `[arXiv 2610.10447 p.7]`.
- **Where sources disagree** when they do.
- **Confidence and gaps**: what is solid, what rests on one source, what you could not verify or reach (blocked
  pages, paywalls), and what is speculation.
- **Sources**: the primary sources used, as links.

Keep it as long as the question needs; dense facts over padding.

**Always deliver the report as a document**: write the full report to `outputs/<topic>-report.md` in the chat's work
folder (or the format the user asked for, e.g. .docx or .pdf with that skill). Research tools hand over a report the
user can open, keep and export (a report exportable to PDF or a document; long work goes to a file in the side
panel). Then answer in chat with the summary, the 3-6 key findings with their
sources, the confidence-and-gaps lines, and the file's name. The chat answer is not a substitute for the file.

## 7. Before you send

- Every number in the summary appears in a section with its source.
- Every cited source was actually fetched or read in this chat (by you or a subagent), not recalled from memory.
- Label what is your own reasoning or inference, not from a source.
- `outputs/<topic>-report.md` exists and holds the whole report (check with read or ls).
