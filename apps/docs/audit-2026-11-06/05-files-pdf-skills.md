# Audit 2026-11-06 / 05: uploaded files, PDFs, vision, citations, spreadsheets, Agent Skills

Scope: harness `D:\arcnave-local\harness\` as run by `config.desktop.yaml` (native Windows backend). This was a read-only
audit: no code, config, model server or VM was touched.

Docs fetched on 2026-11-06 as markdown: platform `build-with-claude/{pdf-support,vision,files,citations,search-results}`,
`agents-and-tools/agent-skills/{overview,best-practices,quickstart}`; Claude Code `skills.md`, `tools-reference.md` and
`permissions.md`; and `anthropics/skills` `skills/{pdf,docx,xlsx,pptx}/SKILL.md`. I diffed each one against the
2026-10-29 copies in `D:\anthropic-research-cache\inv\raw\` (blank lines and code samples left out). The claude.ai
support articles on uploads are not in `platform.claude.com/llms.txt` or `code.claude.com/docs/llms.txt`, so they were
**not checked**.

The model is Qwen3.8-Flash-Next on vLLM. Images cost w*h/1024 tokens with no cap, and the served window is 974,592
tokens (`config.desktop.yaml:59`). Anthropic API limits are treated as practices to copy.

Line numbers are as of 2026-11-06. The harness has uncommitted changes in `orchestrator.py`, `prompts.py` and
`config.desktop.yaml`, and the numbers are taken from those working-tree files.

## 1. Rule table

Doc URLs, abbreviated in the table:
- PDF = https://platform.claude.com/docs/en/build-with-claude/pdf-support
- VIS = https://platform.claude.com/docs/en/build-with-claude/vision
- FILES = https://platform.claude.com/docs/en/build-with-claude/files
- CIT = https://platform.claude.com/docs/en/build-with-claude/citations
- BP = https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices
- OV = https://platform.claude.com/docs/en/agents-and-tools/agent-skills/overview
- CCS = https://code.claude.com/docs/en/skills
- CCT = https://code.claude.com/docs/en/tools-reference
- CCP = https://code.claude.com/docs/en/permissions

| ID | Current doc rule (+ URL) | Harness now (file:line, what it does) | Verdict | Impact | Proven fix (source) or "no documented method" | Confidence |
|---|---|---|---|---|---|---|
| BUILD-25-01 (page cap) | Max pages per request: "600 (100 when the request's context window is under 1M tokens)". PDF, Limits table | `config.desktop.yaml:91-93` sets `attach_pdf_pages: 600` and its comment cites "Claude's 600-page request limit". `orchestrator.py:783-797` lets pages in while they fit in 0.5 x window: 974,592 x 0.5 = 487K tokens at about 3,562 tokens per page estimate (`orchestrator.py:784-785`), so a PDF of up to about 136 pages is put whole into the first message. The served window is under 1M, so Claude's own cap would be 100. `config.py:204-207` (default 20) states the 100-page rule correctly, but the yaml overrides it. | DIFFERENT | M (a 100-136-page textbook chapter puts 350-480K tokens into turn 1; long-context quality on Qwen is an open CHECK, BUILD-07-02) | Set `attach_pdf_pages: 100`, which is the documented cap for windows under 1M (PDF, Limits table). | docs explicit (limit); inferred that the API limit is a good quality cap for Qwen |
| BUILD-25-01 (encryption) | Format: "Standard PDF (no passwords/encryption)". PDF | `tools/docs.py:67-75`: `pdf_page_count` returns 0 when `pdfinfo` fails. `tools/docs.py:397` then tells the agent that poppler is missing "or the PDF is damaged", which is wrong for a locked file. `skills/pdf-tools/SKILL.md` Steps line 1 does tell the agent to check `Encrypted: yes`. | PARTIAL | L | No documented method. The doc states only the requirement, not how to report it. Naming the real cause (encrypted) is a plain bug fix: reproduce it first with a locked PDF. | docs explicit (rule); inferred (pdfinfo behaviour not tested) |
| BUILD-25-02 | Dense PDFs "can fill the context window before reaching the page limit". PDF | `orchestrator.py:783-805`: an estimate before rendering, then the real token count after rendering, both against the room. A PDF that does not fit falls back to `view_pages` (trajectory `attach_skipped`, t_7845dcbcb2: 52 pages, 185K tokens estimated vs 131K room). | SAME | - | - | docs explicit |
| BUILD-25-07 / -08 | "converts each page ... into an image"; page text is provided alongside. PDF | `tools/docs.py:449-476` (`pdf_pages_for_message`) and `context.py:257-268`: one user message with a label, the image and the text for each page. `read_media` (`tools/docs.py:352-447`) does the same per call. | SAME | - | - | docs explicit |
| BUILD-25-10 / BUILD-26-02 (PDF) | "Place PDFs before text in your requests"; images before text works best. PDF, VIS | **Changed since 10-29 (was DIFFERENT):** `orchestrator.py:481-485` adds the attached pages before the user text. `api.py:183-191` puts the `[Attached]` summaries before the question. | SAME | - | - | docs explicit |
| BUILD-26-02 (uploaded image) | "Claude works best when images come before text". VIS | `orchestrator.py:787`: `_attach_pdf_pages` skips everything that is not `.pdf`. An uploaded JPG/PNG is not transcribed under `scan_route: image` (`ingest.py:486-489`). The model gets only a text notice and has to spend a call to see it. Trajectory t_649e383ad2 [10.9]: the model first read `pages/001.md`, got the "[scan page: ... not transcribed]" stub, and only then saw the image. That is one extra model call (about 4-5 s) on every photographed question. | DIFFERENT | M-H (students send photos of questions) | Put each uploaded image (prepared as `read_media` does: upright, long side 2,000 px) into the message before the question, the same way PDF pages are put in. Source: VIS, "Claude works best when images come before text"; the image counterpart of BUILD-25-10. | docs explicit (ordering); trajectory evidence (extra step) |
| BUILD-25-05 / BUILD-28-03 | "For .docx files containing images, convert them to PDF format first". FILES | `ingest.py:495-501`: docx and pptx are read as XML text only, so pictures, diagrams and charts in a Word or PowerPoint upload are never seen. LibreOffice is installed (`D:\arcnave-local\tools\libreoffice\program\soffice.exe`, wired up in `sandbox.py:152-157`). | DIFFERENT (unchanged since 10-29) | M | At ingest, convert docx/pptx that contain images to PDF with `soffice --headless --convert-to pdf`, then use the PDF route (page image and text). Source: FILES, "Working with other file formats". | docs explicit |
| BUILD-25-12 | "Rotate pages to proper upright orientation". PDF | `config.desktop.yaml:90` `auto_rotate: true`; `tools/docs.py:278` `page_rotation`. | SAME | - | - | docs explicit |
| BUILD-25-13 | "Use logical page numbers (from PDF viewer) in prompts". PDF | The read output heading is `## Page N (printed page X)` (`tools/docs.py:431-433`), and `skills/research/SKILL.md:20` says `p.N` is the PDF page. `prompts.py:150-151` says only "cite the page you used" and does not say which number. | SAME (minor ambiguity) | L | - (the project's own CLAUDE.md asks for printed pages in the arcnave pipeline; that is an owner choice, not a doc rule) | docs explicit |
| BUILD-25-14 / -15 | Split large PDFs into chunks; cache PDFs for repeated queries. PDF | `fs.py:38`, `fs.py:187-188` and `tools/docs.py:398-407`: a PDF over 10 pages is read in ranges of at most 20 (CCT: "up to 20 pages at a time"). Attached pages are never stubbed (`context.py:277-279`), so they stay in the cached prefix. | SAME | - | - | docs explicit |
| BUILD-26-04 | Introduce each of several images with a short label ("Image 1:"). VIS | `context.py:263-266`: a `## <label>` text part comes before each page image. | SAME | - | - | docs explicit |
| BUILD-26-05 | Earlier images stay available in later turns. VIS | Viewed images are stubbed past 40, down to 30 (`config.py:202-203`, `context.py:272-296`); attached pages are exempt (`context.py:277-279`). | PARTIAL (deliberate) | L | - | docs explicit |
| BUILD-26-06 (CHANGED) | The many-image (>20) per-image limit is now "neither dimension exceeds 3,000 px" (it was 2,000). VIS | `config.py:200`: 2,000 px long side. That is still within the limit; the `config.py` comments that cite the 2,000-px rule are now out of date. | SAME | L | None needed. Any change in pixel size should be measured on Qwen's w*h/1024 cost: a 3,000-px page is about 6,200 tokens. | docs explicit |
| BUILD-26-09 / -10 | High-resolution tier: long edge 2,576 px, at most 4,784 visual tokens per image; "downsample" when the fidelity is not needed. VIS | `tools/docs.py:150-157`: the Qwen cost is measured, not capped. Page and photo renders are held to 2,000 px (`tools/docs.py:357-358, 384-386`), so about 2,762 tokens each. Zoom crops are rendered at up to 8,000 px and then cut back to 2,000 (`tools/docs.py:33, 413`). | SAME | - | - | docs explicit |
| BUILD-28-01 | Upload once and reference it many times. FILES | `api.py:183-191`: attachments are referenced by content hash and linked into the workspace; `ingest.py:623-653` writes the summary. | SAME | - | - | docs explicit |
| BUILD-28-03 (datasets) | "To analyze datasets instead of reading them as text", use code execution. FILES | `skills/xlsx-analysis/SKILL.md:4` has `paths` for xlsx/xlsm/csv/tsv, so the skill auto-loads when such a file is attached (`orchestrator.py:753-770`). `ingest.py:252, 319-321` caps the text view at 2,000 rows and says so. | SAME | - | - | docs explicit |
| BUILD-29-01 / -02 | Built-in citations are "guaranteed to contain valid pointers"; prompt-based citations are not. CIT | `prompts.py:150-151`: citing is asked for in the prompt only. Nothing checks that a cited `[file p.N]` exists or was read in this chat. vLLM has no citation blocks. | PARTIAL (unchanged) | M (the project rule says answers must cite evidence) | Partly documented: CIT's new parse step 4 says to "Check that each field has a value and at least one citation". A presence check is therefore a documented practice. Checking that a cited page exists has **no documented method** for prompt-based citations. | docs explicit (presence check); inferred (applying it to prompt citations) |
| NEW-05-01 (CIT, new) | "Avoid user or system prompts that ask for only JSON"; such prompts yield few or no citations. CIT, SEARCH-RESULTS | `parsers.py:128,145` say "Return ONLY a JSON array", but they are the ingest parser prompts: `parser_backend` is "off" (`config.py:181`, not set in the desktop yaml) and nothing there is cited. No chat prompt or skill asks for JSON only (grep of `prompts.py`, `tools/*.py`, `skills/*/SKILL.md`). | N/A (SAME in chat) | - | - | docs explicit |
| NEW-05-02 (CIT, new) | To extract fields with a citation each, answer "one line per field" and parse the lines. CIT | `skills/pdf-tools/SKILL.md` writes extracted rows to `rows/page_NNN.csv`, so every row carries its page. That is the file-based equivalent. | SAME (in spirit) | L | - | inferred |
| BUILD-29-11 | Scanned pages with no text layer cannot be cited (no image citations). CIT | The harness asks the model to cite scanned pages it saw as images, at page level (`prompts.py:150-151`). | DIFFERENT (deliberate, unchanged) | L | - | docs explicit |
| OV / TOOLS-34-16, GH1-06-16 | Three levels: metadata always loaded, SKILL.md when triggered, resources only when needed. OV | `prompts.py:374-379` and `orchestrator.py:223`: a name and description line per skill goes into the system prompt. `tools/skill.py:165-208`: `load_skill` returns the body inside `<skill_content>` and lists the resources without reading them. | SAME | - | - | docs explicit |
| BP (name / description fields) | `name` at most 64 characters, lowercase letters, numbers and hyphens, no reserved words; `description` at most 1,024 characters, no XML tags; "Always write in third person". BP | All 9 descriptions are 467-647 characters with no `<`, written in the third person ("Reads...", "Gives..."), and the names are valid. `skills.py:95-97` does not validate any of this, so the name is taken as written (CC2-01-26 is still MISSING). | SAME (content) / MISSING (check) | L | Validate the fields in `SkillRegistry.reload` against the BP "Technical notes" limits and leave out a skill that fails. Source: BP, CCS "Characters a skill name can't hold". | docs explicit |
| CC2-01-66 / -176 | Each listing entry is capped at 1,536 characters; the listing budget is 1% of the window. CCS | No cap in code (`prompts.py:374-379`), but the total is about 5,000 characters against a 1% budget of about 9,700 characters. | SAME in effect | L | (cap still not in code; not needed today) | docs explicit |
| NEW-05-03 (CCS) | claude.ai and API uploads accept only `name`, `description`, `license`, `compatibility`, `metadata`, `allowed-tools`. CCS | `skills/pdf-tools/SKILL.md:4` and `skills/xlsx-analysis/SKILL.md:4` use top-level `paths`, a Claude Code-only field. That is harmless here because the harness never uploads skills to Anthropic. | N/A | - | - | docs explicit |
| CCS "Pre-approve tools" (allowed-tools) | `allowed-tools` grants the listed tools "without prompting you" for that turn. CCS | `skills.py:95-105` does not read `allowed-tools`. A `tamil-terms` bash grep with `a|b` is asked for approval (`orchestrator.py:1549-1566`: `_RO_SPLIT` splits on `|` inside quotes). The 11-05 review measured a 173 s wait (t_2b33ff9b23). | MISSING | H (part of F1) | Read `allowed-tools` (one of the six spec fields) and pre-approve `Bash(grep *)` for `tamil-terms`. Source: CCS "Pre-approve tools for a skill". The direct bug fix is still the 11-05 review F1(b): split the command shell-aware before classifying (CC IAM docs). | docs explicit |
| CCS supporting files (F1 a) | Bundle files "read only when needed"; `${CLAUDE_SKILL_DIR}` points to them. CCS, OV | Re-checked, still broken. Skill copies sit outside the user's folder (`sandbox.py:354-361`, `data\skillcopies\<hash>`). The `grep` tool limits its search to the workspace (`tools/fs.py:418-426`) and skips the glossary (`tools/fs.py:436-456`) with a wrong reason ("a symlink that points outside the workspace"). `read` can open skill copies (`sandbox.py:363-366`), but the skill says to grep (`skills/tamil-terms/SKILL.md:12`). | DIFFERENT | H | Allow the skill-copies root in `_contain_root`, as `/spill` already is. Source: the skill's files must be reachable on demand (OV progressive disclosure, Level 3); read access outside the working folder works like Claude Code's additional directories (CCP, "Working directories"). | docs explicit (resources must be readable); inferred (mapping to additional directories) |
| (no doc rule) glossary coverage | - | `skills/tamil-terms/references/glossary.csv`: 117 rows, still none for carbon dioxide, chlorophyll, stomata or glucose (grep 2026-11-06). Photosynthesis is in the inline list. | - | H | No documented Anthropic method for vocabulary content. The 11-05 review F1(c) proposes the repo's own book-grounded `arcnave terms <book>` (CLAUDE.md). | - |
| BP / ENG2-04-09, GH1-06-31.., D3 | "Create evaluations BEFORE writing extensive documentation"; "At least three evaluations created"; compare against a run without the skill. BP | `tests/test_claude_skills.py` and `tests/test_fix_prompt_skills.py` test scripts and prompt text only. There is no model-in-the-loop eval per skill, no trigger eval and no run without the skill to compare. | MISSING (unchanged) | M (tamil-terms faults went unseen until the 11-05 trajectory read) | Three scenario evals per skill, each run with and without the skill. Source: BP "Evaluation and iteration". | docs explicit |
| BP consistency / out-of-date text | Use "consistent terminology"; keep instructions current. BP | `skills/research/SKILL.md:22` says `view_pages` reads "at most 8 pages per call, one vision request per page". On the desktop's image route the tool attaches up to 20 pages to the agent's own context instead (`tools/docs.py:498-509`, `config.py:201`), so the skill contradicts the tool description. | DIFFERENT | L-M | Rewrite the line to match the image route. Source: BP checklist ("Consistent terminology", no out-of-date information). | inferred |
| BP reference files with a ToC | Reference files over 100 lines need a table of contents at the top. BP | `glossary.csv` (117 lines) is data the skill searches with grep, not prose to read. | N/A | - | - | inferred |
| CCS content lifecycle | Skill content "stays there across later turns"; a repeated identical load adds a short note instead of a second copy. CCS | `context.py:33` keeps `load_skill` results out of clearing (`PROTECTED_TOOLS`); `tools/skill.py:172-174` returns the "already loaded" note. Harness notes are now kept in history (`context.py:205-212`), which fixes 10-29 B2 for auto-loaded skills too. | SAME | - | - | docs explicit |
| CC1-04-15 / CCS compaction | After compaction the "most recent invocation of each skill" is re-attached, first 5,000 tokens each, 25,000 tokens in total, filled starting from the most recently invoked skill. CCS | `orchestrator.py:49` uses 20,000 / 100,000 characters (about 5K / 25K tokens), which matches. `orchestrator.py:1480` iterates `sorted(skills_loaded)`, which is alphabetical, so the newest skill can be the one dropped. | DIFFERENT (order) | L | Fill the budget newest first: record the load order in `load_into` and iterate it in reverse. Source: CCS "Skill content lifecycle". | docs explicit |
| CCS `paths` | With `paths` set, "Claude loads the skill automatically" for matching files. CCS | `orchestrator.py:753-770` (attached files) and `orchestrator.py:819-848` (opened files), matched with `skills.py:39-53, 120-124`. | SAME | - | - | docs explicit |
| CCT Read (PDF / images) | PDFs over 10 pages are read in ranges of "up to 20 pages at a time"; large images are downscaled. CCT | `fs.py:38`; `tools/docs.py:357-358, 398-407`; `prepare_image` (`tools/docs.py:168-204`). | SAME | - | - | docs explicit |
| GH skills pdf / docx / xlsx / pptx | anthropics/skills SKILL.md files | Byte-identical to the 10-29 copies, so the rows in `10-gh-skills.md` stand. | (no change) | - | - | docs explicit |

## 2. Rules new or changed since the 10-29 tables

1. **Vision, many-image limit (BUILD-26-06, changed).** The per-image limit for requests with more than 20 images went
   from 2,000 to 3,000 px. The harness's 2,000 px still complies; only the comments in `config.py` are out of date.
2. **Citations, "Get structured data with citations" (new section).** It says to ask for one line per field, avoid
   prompts that ask for only JSON (they yield few or no citations), parse the lines, and "Check that each field has a
   value and at least one citation". Search results gained a pointer to the same rule. The harness has no JSON-only chat
   prompts (NEW-05-01: N/A); the presence check is the only documented piece that applies to prompt-based citing
   (BUILD-29-02).
3. **PDF support.** The Amazon Bedrock section was removed (N/A). The 600 / 100-page rule is unchanged in the docs, but
   the harness changed: the desktop yaml now sets 600 on a window under 1M (finding 3).
4. **Claude Code skills.** A new `effort` frontmatter field and a `/doctor` usage check were added; neither applies. The
   rules on the spec's six fields, the 1,536-character cap, the 1% budget and compaction re-attach were already there on
   10-29.
5. **Agent Skills overview / quickstart.** The status changed from "ga" to "stable", the Ultra plan was added for
   claude.ai custom skills, the statements about org-wide sharing were removed, and the quickstart now has CLI sign-in
   steps. None of this changes a harness rule. Best-practices: no change.
6. **Files API.** Wording only.
7. **Harness-side changes that flipped a verdict.** BUILD-25-10 (PDF before the question) went from DIFFERENT to SAME
   (`orchestrator.py:481`). The 10-29 B2 problem (harness notes dropped after one step) is fixed (`context.py:205-212`),
   so auto-loaded skill bodies now stay in context.

## 3. Top 5 findings by impact

1. **The tamil-terms glossary still cannot be reached on the desktop (DIFFERENT, H, docs explicit + code re-read).**
   Both routes from the 11-05 review are unchanged:
   - The `grep` tool limits its search to the workspace and skips the skill copy (`tools/fs.py:418-426`).
   - A bash grep with `|` asks for approval (`orchestrator.py:1549-1566`).
   - The glossary still lacks core biology terms (117 rows).

   Fixes:
   - Allow the skill-copies root in `_contain_root` (OV progressive disclosure; CCP additional directories, inferred mapping).
   - Split the bash command shell-aware before classifying it (11-05 F1(b)), and/or support `allowed-tools` (CCS "Pre-approve tools for a skill").
   - Fill the glossary with the repo's `arcnave terms`. This is the project's own tool, not a doc rule.
2. **An uploaded photo is not put into the message (DIFFERENT, M-H, docs explicit + trajectory).** Only PDFs are
   attached up front (`orchestrator.py:787`). A photographed question costs an extra call and a wrong first read
   (t_649e383ad2 [10.9]). Fix: put uploaded images in before the question, as is already done for PDFs (VIS "images come
   before text").
3. **PDF attach cap is 600 on a window under 1M (DIFFERENT, M, docs explicit for the limit).** With
   `config.desktop.yaml:93` and a 0.5-window room check, up to about 136 pages (about 480K tokens) can go into turn 1.
   Claude's documented cap for this window size is 100. Fix: `attach_pdf_pages: 100` (PDF, Limits table). Whether 100
   pages is still too many for Qwen's long-context quality is an open check; the docs say nothing about it.
4. **Pictures inside Word and PowerPoint uploads are never seen (DIFFERENT, M, docs explicit).** `ingest.py:495-501`
   reads the XML text only, although LibreOffice is installed. Fix: convert docx/pptx that contain images to PDF, then use
   the PDF route (FILES "For .docx files containing images, convert them to PDF format first").
5. **No skill evaluations (MISSING, M, docs explicit).** Only script and prompt-text unit tests exist. There is no
   three-scenario eval per skill and no comparison with a run without the skill (BP "Evaluation and iteration"); this is
   why the tamil-terms failures surfaced only through reading trajectories.

   Smaller items:
   - The research skill's stale `view_pages` line (L-M).
   - Compaction re-attaches skills in alphabetical, not newest-first, order (L; CCS content lifecycle).
   - An encrypted PDF is reported as "damaged / poppler missing" (L; no documented method for the message).
   - Skill name and description are not validated (L; BP technical notes).
