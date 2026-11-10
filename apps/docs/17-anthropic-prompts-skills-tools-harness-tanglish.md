# Rules-a harness la enforce pannunga, prompt la illa

English version: docs/17-anthropic-prompts-skills-tools-harness.md

**Summary (short-a)**

- Main finding: every time nadakka vendiya edhuvum deterministic harness code la (hooks, deny rules, sandbox, validators) irukkanum; prompt, CLAUDE.md, skills ellam advisory context dhaan, model ignore pannalaam.
- Caveat: ella numbers-um Claude models la dhaan measure pannadhu; Qwen 27B la re-test pannanum, especially "scaffolding-a remove pannunga" advice.
- Change 1: 13 tool descriptions-um error strings-um rewrite pannunga (what / when / when-not / caveats).
- Change 2: 8 skills ku gotchas, validators, verify loops add pannunga; frontmatter-a spec-valid aakkunga (`depends` → `metadata`).
- Change 3: `load_skill` ku enum name, masking exemption kudunga.
- Change 4: per-turn reminder channel-um oru task tool-um add pannunga.
- Change 5: completion gate-a Stop-hook style deterministic check + prose-blind grader aakkunga.
- Change 6: ovvoru run-um typed terminal reason oda log aaganum.

Anthropic oda official sources ellam oru principle la agree pannudhu: **every time nadakka vendiyadhu deterministic harness code la (hooks, deny rules, sandbox, validators) irukkanum; prompts, CLAUDE.md files, skills ellam advisory context, model ignore pannalaam** ([Claude Code best practices](https://code.claude.com/docs/en/best-practices); [Memory](https://code.claude.com/docs/en/memory)). Naalu areas:

- **Prompts**: sectioned, static, cacheable; per-turn state labelled reminders-a inject aaganum.
- **Skills**: chinna open protocol (name, description, progressive disclosure); real value gotchas, scripts, validate-fix loops la.
- **Tools**: descriptions-um error strings-um system prompt-a vida adhiga weight.
- **Harness**: typed termination, ovvoru call ku munnadi budget check, contiguous tool results, disk la irundhu state re-inject pannra compaction, capped subagents, outcome-graded evals.

ArcNave la skeleton perumbaalum already irukku (bwrap plus allowlist proxy, approval gate, budget notes, loop detection, completion gate, masking plus summary compaction, MEMORY.md, load_skill). Periya gaps naalu: (1) 9-rule prompt flat, per-turn reminder channel illa; (2) skill bodies la gotchas-um verification loops-um illa; (3) tool contracts (error strings, truncation notices, output caps) unspecified; (4) task-list tool illa — Anthropic idha older and unknown models ku innum enable pannudhu. Main caveat: **ella quantitative result-um Claude models la dhaan measure pannadhu**, and Claude improve aaga Anthropic scaffolding-a (task lists, context resets, emphatic wording) remove pannidichu. 27B open model probably scaffolding thevaippatta older Claude models maadhiri, so "remove it" advice dhaan Qwen la romba re-test panna vendiyadhu.

## Anthropic oda own prompts sectioned-a, third-person la, perumbaalum static-a irukku

### Published claude.ai prompts kaattradhu: transfer aagradhu structure, length illa

Release-notes pages Haiku 3 la irundhu Opus 5.5, Fable 5.1 varaikkum claude.ai and mobile-app system prompts-a publish pannudhu; ivai "periodically updated", API ku apply aagaadhu ([System prompts overview](https://platform.claude.com/docs/en/release-notes/system-prompts/overview)). Latest Opus 5.5 prompt (**September 22, 2026**) ellathayum oru outer `<claude_behavior>` tag la wrap pannudhu; ulla ombodhu named sections order la: product information, refusal handling, legal and financial advice, tone and formatting (nested list rules oda), user wellbeing, reminders, evenhandedness, responding to mistakes, knowledge cutoff. **Tool or search sections illa** — behaviour layer mattum ([Opus 5.5 prompt](https://platform.claude.com/docs/en/release-notes/system-prompts/claude-opus-5-5)).

Anju craft choices ([Opus 5.5 prompt](https://platform.claude.com/docs/en/release-notes/system-prompts/claude-opus-5-5)):

- Rules third person la ("Claude does X"), "You are…" illa.
- `{{currentDateTime}}` placeholder date-a anchor pannudhu.
- Worked examples `<example>` blocks la, `<rationale>` oda.
- Vera edhuvum cover pannaadha case ku oru fallback rule: enna help pannum nu sollitu oru question kekkanum.
- Capitals romba konjam hard lines ku mattum (e.g. child safety).

Clarifying-question discipline-um irukku (response ku max oru question, ambiguous query-a first try pannu), plus input-grounding rule: prompt la file irukkra maadhiri therinjaalum irukkanum nu illa, Claude thaane check pannum ([Opus 5.5 prompt](https://platform.claude.com/docs/en/release-notes/system-prompts/claude-opus-5-5)). Prompt pala aayiram words. Single GPU 27B model ku length-a vida structure (outer tag, named sections, reasons oda examples, fallback, kammi emphasis) dhaan nalla transfer aagum.

### Claude Code oda prompt ungalukku theriyaadha oru preset; custom harness edhayum inherit pannaadhu

Agent SDK moonu starting points kudukkudhu: tool calling mattum "covers" pannra minimal default (safety instructions illa); CLI use pannra `claude_code` preset (tool-usage and security instructions, optional `append`); fully custom string ([Modifying system prompts](https://code.claude.com/docs/en/agent-sdk/modifying-system-prompts)). Preset human paakra repository coding agent ku dhaan suit, perumbaalum coding guidance. Own prompt ku naalu reasons: different surface, identity, permission model, non-coding tasks — ArcNave ku naalum irukku. Custom prompt la default tool guidance include pannalana poyidum, safety-a neenga add pannanum: "You take responsibility for replacing the tool guidance and safety instructions" ([Modifying system prompts](https://code.claude.com/docs/en/agent-sdk/modifying-system-prompts)). Preset text publish aagala ("Claude Code's system prompt isn't published"); categories mattum theriyum: tool usage, security and safety, software-engineering guidance (changes scope, comments, work verify pannradhu) ([Settings](https://code.claude.com/docs/en/settings); [Output styles](https://code.claude.com/docs/en/output-styles)).

Adhiga transferable lesson **context enga pogudhu** ([Modifying system prompts](https://code.claude.com/docs/en/agent-sdk/modifying-system-prompts)):

- CLAUDE.md system prompt ku apram user message-a varudhu, "default behaviour-a override pannum" nu oru line oda; SDK system prompt-a thodaadhu ([Memory](https://code.claude.com/docs/en/memory)).
- Same `<system-reminder>` channel la environment details, skill and subagent lists, hook `additionalContext`, task-list nudges, file-changed notes, commit attribution varudhu. Custom prompt indha channel-a explain pannanum: reminders application kitta irundhu varra context, user messages illa.
- Static/dynamic parts `SYSTEM_PROMPT_DYNAMIC_BOUNDARY` la split, so static part cache aagum.
- Mid-session changes adutha user message la illa hook context-a fact maadhiri (e.g. workspace ippo read-only), system prompt edit illa. User-turn instructions "carry marginally less weight".
- Tool-specific procedure tool descriptions la: commit and PR rules Bash tool description la, system prompt la illa.

### Best-practices page tagged snippets kudukkudhu; adhoda "soften it" advice Claude-tuned

Living prompting page: context illaadha brilliant new employee ku brief pannra maadhiri clear-a, direct-a irunga; rule ethukku nu explain pannunga ("Claude can generalize from the explanation"); "pannaadha" ku badhila "pannu" nu sollunga; `<example>` tags la 3–5 relevant, diverse examples. Consistent XML tags, long documents first, query last — 20k-token inputs la idhu quality-a up to 30% improve pannalaam. Answer ku munnadi relevant passages-a `<quotes>` la quote pannunga — ArcNave oda cite-the-textbook rule ku nalla fit ([Prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices)).

Agentic snippets ([Prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices)):

- `<investigate_before_answering>`: open pannaadha code pathi speculate panna koodadhu.
- Reversibility: destructive, hard-to-reverse, externally visible actions ku munnadi kelu; `--no-verify` maadhiri shortcuts forbidden.
- Overengineering: request pannadhu illa clearly necessary changes mattum.
- Parallel calls: independent calls parallel la, parameters guess panna koodadhu.
- Context awareness: context compact aagum, early-a stop pannaadha; window refresh ku munnadi state save pannu.
- Subagents: parallel illa isolated work mattum delegate.
- File cleanup: end la temporary files remove.

Sila advice recent Claude overreact pannradhaala mattum dhaan. Opus 4.5+ "might now overtrigger", so "CRITICAL: You MUST use this tool" ku badhila plain "Use this tool when…", blanket "if in doubt, use [tool]" drop, Opus 5 la over-verification create pannra self-verification instructions remove ([Prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices); [Prompting Claude Opus 5](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-opus-5)). Claude Code page-um ALL-CAPS, "think hard", "keep going" ellam obsolete nu solludhu ([Claude Code best practices](https://code.claude.com/docs/en/best-practices)). Idhu Claude calibration, general truth illa. Open models ku relevant aana Opus 5 finding: thinking off la model sila neram tool calls-a text-a ezhudhichu illa tags leak aachu. Cheap mitigation: tool call ku munnadi oru brief sentence sollalaam, endha tool-um fit aagalana adha sollanum ([Prompting Claude Opus 5](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-opus-5)). vLLM tool parsers vazhiya serve pannra open models-um idhe failure family.

Context-engineering post (September 29, 2025): target "right altitude" — brittle hard-coded if-else-kum, shared context assume pannra vague guidance-kum naduvula; XML illa Markdown sections, minimal start, observed failure modes la irundhu mattum grow ([Effective context engineering](https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents)). Prerequisite: prompt work ku munnadi success criteria-um empirical test vazhiyum venum ([Prompt engineering overview](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/overview)). ArcNave oda flat 9-rule, roughly 340-token prompt ku: neelam aakkaadheenga, restructure pannunga — named sections, ovvoru rule ku reason, oru fallback, reminder channel explanation, eval transcript failures oda mattum growth.

## Skills oru chinna open protocol; value gotchas-um verify loops-um la dhaan

### Spec romba chinnadhu, ArcNave oda `depends` field adha break pannudhu

agentskills.io open spec padi skill = directory, required `SKILL.md` (YAML frontmatter plus Markdown), optional `scripts/`, `references/`, `assets/`. Required fields rendu: `name` (1–64 lowercase characters and hyphens, directory name oda match) and `description` (up to 1,024 characters, enna pannum + eppo use). Optional: `license`, `compatibility`, string-to-string `metadata` map, experimental `allowed-tools`. Progressive disclosure: **about 100 tokens metadata eppovum load, 5,000 tokens and 500 lines ku keezha body activation la, resources read pannumbodhu mattum**; file references one level deep ([agentskills.io specification](https://agentskills.io/specification)). Skills October 16, 2025 launch, December 18, 2025 open standard ([Skills announcement](https://claude.com/blog/skills)). Non-Claude agents-um same skills use panna dhaan standard — exactly ArcNave situation.

Unknown frontmatter keys: Claude Code silent-a ignore pannum; claude.ai uploads and Skills API aaru spec fields mattum allow: "Other keys cause a hard error" ([Claude Code skills](https://code.claude.com/docs/en/skills)). So `depends` non-portable. Spec-clean form `metadata: {arcnave-depends: "chart"}` — metadata values strings, keys reasonably unique ([agentskills.io specification](https://agentskills.io/specification)). Validators: reference library la `skills-ref validate`, skill-creator la `quick_validate.py` ([agentskills.io specification](https://agentskills.io/specification); [anthropics/skills](https://github.com/anthropics/skills)).

### Implementer guide `load_skill` ku oru spec maadhiri irukku

Harness authors ku agentskills.io guide ArcNave design oda almost one-to-one map aagudhu ([agentskills.io client guide](https://agentskills.io/client-implementation/adding-skills-support.md)):

- Catalog = name, description, location oda XML `<available_skills>` block, system-prompt section la illa activation tool description la, plus "task match aanaa tool-a call pannu" nu oru line. Disabled/unavailable skills fully hide, activation la fail illa.
- Activation tool `name` parameter **valid skill names enum ku constrain** — hallucinated names varaadhu.
- Body frontmatter strip panni `<skill_content name="…">` la wrap, skill directory path-um `<skill_resources>` file list-um oda; resources eager-a read pannaadhu.
- Loaded content **compaction and pruning la irundhu exempt**; repeat activations dedupe.
- Project-level skills trust check pinnaala — cloned repo instructions inject pannalaam.

Claude Code lifecycle facts ([Claude Code skills](https://code.claude.com/docs/en/skills)): loaded skill context la irukkum, **adutha turns la re-read aagaadhu**. Compaction ku apram skill ku up to 5,000 tokens thirumbi varum, combined 25,000-token budget — head mattum survive aagalaam, so mukkiyamaanadha top la podunga. Listing budget context window oda 1%, entry ku 1,536 characters cap; over budget aanaa least-used skills descriptions first drop, names eppovum irukkum. Every time hold aaga vendiya rule hook la, skill prose la illa.

### Authoring guidance prose-a vida defaults, gotchas, scripts, evals-a favour pannudhu

Platform page context window-a "a public good" nu solludhu: ovvoru paragraph-um token cost-a justify pannanum; freedom-a fragility ku match pannu — open tasks ku high-freedom heuristics, fragile tasks ku exact scripts ("Do not modify the command"). Options menu ku badhila oru default + escape hatch. Complex tasks ku copy-and-tick checklists plus "run validator → fix errors → repeat" loop; high-stakes batch ops ku `changes.json` oda plan-validate-execute. Scripts problems-a solve pannanum, defer illa; constants documented, "voodoo" values illa ([Skills best practices](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices)). agentskills.io version gotchas section-a "the highest-value content in many skills" nu solludhu; generic "see references/" illaama ovvoru reference file-um eppo read pannanum nu sollunga; traces la agent same helper-a reinvent pannaa script bundle pannunga ([agentskills.io best practices](https://agentskills.io/skill-creation/best-practices.md)). Agent-facing scripts interactive prompt pannave koodadhu: structured JSON/CSV stdout ku, diagnostics stderr ku, distinct exit codes, `--dry-run`, predictable output size — harnesses often 10–30K characters thaandinaa truncate pannum ([agentskills.io using scripts](https://agentskills.io/skill-creation/using-scripts.md)).

Evaluation first: "Create evaluations BEFORE writing extensive documentation". Skill illaama task run pannu, failures record pannu, moonu scenarios, baseline measure, minimal instructions, baseline ku against iterate. Fresh "Claude B" real tasks pannum, "Claude A" skill refine pannum. **Use panna pora ovvoru model oda-um test pannunga** — Opus ku work aagradhu Haiku ku innum detail venum ([Skills best practices](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices)). Qwen 27B ku Haiku end dhaan safer starting assumption.

### Anthropic oda naalu document skills ArcNave copy panna mudiyra oru recipe share pannudhu

docx, xlsx, pptx, pdf skills source-available reference implementations, ovvonnum roughly 120–250 lines — ArcNave oda 13–22-line bodies-a vida romba neelam ([anthropics/skills](https://github.com/anthropics/skills)). Common recipe: explicit exclusions oda trigger-rich description (docx PDFs, spreadsheets, Google Docs ku illa); read/create/edit-a vera tools ku routing (docx: create ku docx-js, edit ku raw `word/document.xml`, read ku pandoc); library-specific gotchas; mandatory verification loop ([docx SKILL.md](https://raw.githubusercontent.com/anthropics/skills/main/skills/docx/SKILL.md)).

- **docx**: `ShadingType.SOLID` black-a render aagum; bullets ku `LevelFormat.BULLET`; table widths DXA units la sum aaganum. Verification: XSD `validate.py` → LibreOffice la PDF render → `pdftoppm` images inspect ([docx SKILL.md](https://raw.githubusercontent.com/anthropics/skills/main/skills/docx/SKILL.md)).
- **xlsx**: `recalc.py` dhaan model validator — status, total formulas, total errors, type ku up to 100 error cells oda JSON; exit code 0 na workbook clean illa nu warn pannum ([xlsx SKILL.md](https://raw.githubusercontent.com/anthropics/skills/main/skills/xlsx/SKILL.md)).
- **pptx**: leftover placeholders grep, validate, 150-dpi images render, ovvoru slide-um overflow ku inspect, fixes ku apram full chain rerun ([pptx SKILL.md](https://raw.githubusercontent.com/anthropics/skills/main/skills/pptx/SKILL.md)).
- **skill-creator**: with-skill and baseline same turn la, evidence oda assertions grade, mean ± standard deviation benchmark. Descriptions ku 20 realistic queries (8–10 trigger aaganum, 8–10 near misses), 60/40 train/test split, query ku 3 runs oda trigger-optimization loop — yenna Claude "tends to undertrigger" ([skill-creator SKILL.md](https://raw.githubusercontent.com/anthropics/skills/main/skills/skill-creator/SKILL.md)).

Qwen triggering bias theriyaadhu, so "pushy description" advice-a inherit pannaama measure pannunga.

## Tool descriptions-um error strings-um system prompt-a vida adhiga weight

### Descriptions dhaan "by far" main lever; adhula what, when, when-not, caveats venum

Tool-definition page: detailed descriptions "by far the most important factor in tool performance". Tool ku at least 3–4 sentences: enna pannum, eppo use pannanum, eppo use panna koodadhu, ovvoru parameter enna maathum, enna return pannaadhu. Related operations-a oru `action` parameter pinnaala consolidate pannunga — fewer, capable tools = kammi selection ambiguity. Names service-prefixed; responses high-signal fields and stable semantic identifiers mattum ([Define tools](https://platform.claude.com/docs/en/agents-and-tools/tool-use/define-tools)). September 2025 tools post: overlapping tools agents-a distract pannum; human-aala endha tool nu solla mudiyalana agent ku-um theriyaadhu ([Writing tools for agents](https://www.anthropic.com/engineering/writing-tools-for-agents); [Effective context engineering](https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents)). `response_format` enum: example la concise **72 tokens vs 206** detailed. UUIDs ku badhila names hallucination-a kurachudhu; prefix-vs-suffix naming effects "vary by LLM" ([Writing tools for agents](https://www.anthropic.com/engineering/writing-tools-for-agents)). 2024 agents essay idha "poka-yoke" nu solludhu: SWE-bench agent la absolute file paths require pannadhum relative-path errors poyidichu; team prompt-a vida tools mela adhiga time spend pannanga ([Building effective agents](https://www.anthropic.com/research/building-effective-agents)). Short prompt + bash + exact-match `str_replace` editor scaffold Claude 3.5 Sonnet oda **SWE-bench Verified la 49%** ([SWE-bench Sonnet](https://www.anthropic.com/engineering/swe-bench-sonnet)).

Rendu Claude API features ku model-agnostic equivalents:

- `input_examples` (1–5 schema-valid example calls) internal testing la complex-parameter accuracy **72% → 90%** ([Advanced tool use](https://www.anthropic.com/engineering/advanced-tool-use)). OpenAI-format tools la indha field illa, so ArcNave complex tools description text la one to three compact example calls embed pannalaam.
- `strict: true` = grammar-constrained sampling, arguments eppovum schema match; illanaa Claude `2` ku `"2"` anuppalaam illa required fields vidalaam ([Strict tool use](https://platform.claude.com/docs/en/agents-and-tools/tool-use/strict-tool-use)). Open-model analogue: vLLM guided JSON decoding.

Forced `tool_choice` thinking-a skip pannum, newest Claude models forcing-a reject pannum ([Define tools](https://platform.claude.com/docs/en/agents-and-tools/tool-use/define-tools)) — so `ask_user`, `confirm_action` ordinary auto-chosen tools-a irukkanum.

### Anthropic oda built-in tools concrete contracts define pannudhu — spirit la verbatim copy pannalaam

- **Text editor**: `old_str` whitespace kooda exact match. Pala matches na evvalavu nu solli innum context kekkum; match illanaa text-a check pannu nu sollum ([Text editor tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/text-editor-tool)).
- **Memory tool**: duplicate-match error matching line numbers list pannum; paths canonicalise, `../` and URL-encoded traversal reject ([Memory tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/memory-tool)).
- **Bash tool**: truncation application velai, API "doesn't truncate tool results". Per-command deadline with process-group kill, interleaved stderr, failures la `is_error`, interactive commands illa, blocklist-a vida allowlist, secrets redaction ([Bash tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/bash-tool)).

Claude Code documented limits = ArcNave ku ready default table:

| Tool | Claude Code behaviour | Source |
|---|---|---|
| Read | Line-numbered, absolute paths, call ku about 25,000 tokens, 256 KB thaandra whole files refuse, offset/limit explain pannra `PARTIAL view` notice, PDFs up to 20 pages ranges la, images crop hint oda downscale | [Tools reference](https://code.claude.com/docs/en/tools-reference) |
| Edit | Exact unique match, "no regex or fuzzy matching", read-before-edit, `replace_all`, non-UTF-8 files refuse | [Tools reference](https://code.claude.com/docs/en/tools-reference) |
| Write | Prior read ku apram mattum whole-file overwrite; U+FFFD content refuse | [Tools reference](https://code.claude.com/docs/en/tools-reference) |
| Bash | 120 s default, 600 s maximum timeout; success output about 30K characters varaikkum inline, apram 2,000-character preview oda file ku save; failures about 10K characters head and tail; timed-out commands message oda background ku | [Tools reference](https://code.claude.com/docs/en/tools-reference); [Env vars](https://code.claude.com/docs/en/env-vars) |
| Glob / Grep | Glob 100 results cap, modification time sort, truncation flag; Grep = ripgrep, default `files_with_matches`; rejected patterns "No files found" illaama error report pannum | [Tools reference](https://code.claude.com/docs/en/tools-reference) |
| Agent | Fresh context, final result mattum return, depth 3, 20 concurrent | [Tools reference](https://code.claude.com/docs/en/tools-reference) |

Grep fix (rejected pattern-a false "No files found" illaama error-a report pannradhu) weaker model ku innum mukkiyam — empty maadhiri success adha thappaana conclusion ku kootittu pogum. Web-fetch tool oda exfiltration defence ArcNave Web toggle ku copy pannalaam: user messages illa earlier tool results la vandha URLs mattum fetch, Claude thaane compose panna URLs illa; credentials carry pannra maadhiri URLs refuse ([Web fetch tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-fetch-tool)).

### Results ellam onna, first-a, complete-a varanum

Tool results call ku udane, endha text-kum munnadi varanum. Result ku separate user message anuppradhu dhaan Claude parallel calls nirutharadhukku "the most common reason" — andha layout adha parallel panna vendaam nu kathukudukkudhu ([Handle tool calls](https://platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls); [Parallel tool use](https://platform.claude.com/docs/en/agents-and-tools/tool-use/parallel-tool-use)). Skip aana call ku-um error result venum, e.g. "Not executed: the preceding write_file call failed". Read-only calls concurrent, side-effecting calls order la; Agent SDK la Read, Glob, Grep parallel, Edit, Write, Bash and unannotated custom tools sequential ([Parallel tool use](https://platform.claude.com/docs/en/agents-and-tools/tool-use/parallel-tool-use); [Agent loop](https://code.claude.com/docs/en/agent-sdk/agent-loop.md)). Untrusted content (web pages, uploads) tool results kulla mattum, system prompt illa user text la illa ([Handle tool calls](https://platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls)). OpenAI-style chat la ovvoru result-um own `role: tool` message, so ArcNave: oru turn results contiguous-a, call order la, harness notes avangalukku apram. Non-Claude chat templates ku Anthropic guidance illa.

### Context editing, compaction, caching ellam oru prefix rule-a follow pannudhu

- **Context editing** (`clear_tool_uses_20250919`): trigger cross aanaa (default 100,000 input tokens) oldest tool results first clear; default last 3 tool uses keep; named tools exempt pannalaam; `clear_at_least` floor irukku yenna **ovvoru clearing-um cached prefix-a invalidate pannum** ([Context editing](https://platform.claude.com/docs/en/build-with-claude/context-editing)).
- **Server-side compaction** default 150,000 tokens; default summary state, next steps, learnings preserve pannum; custom instructions enna survive aaganum nu name pannanum ([Compaction at a token threshold](https://platform.claude.com/docs/en/build-with-claude/compaction-threshold)). Overview ippo available idathula on-demand compaction recommend pannudhu — "response quality degrades as a conversation grows" ([Compaction overview](https://platform.claude.com/docs/en/build-with-claude/compaction)).
- **Cache hierarchy**: tools → system → messages, so **tool definition change ellathayum invalidate pannum** ([Tool use with prompt caching](https://platform.claude.com/docs/en/agents-and-tools/tool-use/tool-use-with-prompt-caching)). vLLM automatic prefix caching-um idhe rule.

ArcNave oda observation masking plus summary compaction correct design: large chunks la mask, `load_skill` and expensive `view_pages` results exempt, tool and system bytes stable.

### Tool search-um programmatic tool calling-um ArcNave ku innum illaadha problems-a solve pannudhu

Tool-selection accuracy "degrades once you exceed 30–50 available tools". Tool search 10+ tools illa 10K tokens ku mela definitions la payoff; about 85% fewer definition tokens, accuracy Opus 4 la 49% → 74%, Opus 4.5 la 79.5% → 88.1% ([Tool search tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/tool-search-tool); [Advanced tool use](https://www.anthropic.com/engineering/advanced-tool-use)). 13 tools oda ArcNave threshold la; `load_skill` already procedure-a defer pannudhu. Programmatic tool calling code-a tools orchestrate panna vidum, intermediates context ku veliya: complex research la **37% tokens** save, aanaa τ²-bench scores maarala, about 8% higher cost; sequential single-call workflows ku benefit illa ([Advanced tool use](https://www.anthropic.com/engineering/advanced-tool-use); [Programmatic tool calling](https://platform.claude.com/docs/en/agents-and-tools/tool-use/programmatic-tool-calling)). ArcNave `wide_research`, `run_subagent` delegation vazhiya same benefit kudukkudhu. Rule of thumb — bottleneck paathu: definition bloat → tool search, large intermediate results → programmatic calling, parameter errors → examples ([Advanced tool use](https://www.anthropic.com/engineering/advanced-tool-use)). "Think" tool (no-op `thought` string) policy-heavy sequential chains la τ-bench airline pass^1 **0.332 → 0.584**; December 2025 update most cases la extended thinking-a recommend pannudhu ([Think tool](https://www.anthropic.com/engineering/claude-think-tool)).

## Claude Code prompt panna mudiyaadha velaiya deterministic controls pannudhu

### Permissions and sandbox: text rules gate pannum, OS boundary mattum dhaan secure pannum

Claude Code controls rendu vagai: non-deterministic (model read pannradhu — prompt, CLAUDE.md, skills) and deterministic (harness "*has* to execute" — hooks, deny rules, managed settings). "If something has to happen every time, make it a hook, a deny rule, or a managed setting." Oru CLAUDE.md line-a thirumba thirumba emphasise pannaa, adhu hook la irukkanum nu sign ([Claude Code best practices](https://code.claude.com/docs/en/best-practices)).

- Order deny → ask → allow, first match wins; allow deny la irundhu exception carve panna mudiyaadhu ([Permissions](https://code.claude.com/docs/en/permissions)).
- Compound commands shell operators la split, `timeout`/`nohup` wrappers strip, deny rules `$(...)` and subshells kulla-um match. Aanaa `Bash(rm *)` `/bin/rm` illa `bash -c`-a stop pannaadhu, so deny rule "isn't a security boundary around the program" ([Permissions](https://code.claude.com/docs/en/permissions)).
- Ella mode la-um (bypass kooda) prompt aagradhu: explicit ask rules, question tool, `rm -rf ~` maadhiri critical-path removals — endha allow rule-um hook-um approve panna mudiyaadhu. `.git`, `.claude`, shell rc files, `.mcp.json` writes eppovum auto-approve illa ([Permission modes](https://code.claude.com/docs/en/permission-modes)).

ArcNave delete/send approval gate = indha "ask" tier; fixed critical-path list-um, harness config, hooks, skills, MEMORY.md cover pannra protected paths-um backing-a venum.

Sandbox design almost ArcNave maadhiri: Linux la bubblewrap + separate network namespace "with no direct route out", Unix socket vazhiya host-side proxy, empty-a start aagra hostname allowlist ([Sandboxing](https://code.claude.com/docs/en/sandboxing)). Internal-a permission prompts **84%** kuranjudhu ([Claude Code sandboxing](https://www.anthropic.com/engineering/claude-code-sandboxing)). Miss panna easy-aana naalu details ([Sandboxing](https://code.claude.com/docs/en/sandboxing)): (1) default-a "most of the machine" read pannalaam, `~/.ssh` kooda — credential paths ku explicit `denyRead` venum; (2) settings, hooks, shell startup files, `.git/hooks` writes writable directory kulla kooda deny; (3) `dangerouslyDisableSandbox` retry normal approval flow vazhiya, `failIfUnavailable` silent unsandboxed run-a thadukkum; (4) native Windows la commands unsandboxed. Open-source runtime dial ku munnadi hostnames resolve panni loopback, private, cloud-metadata addresses refuse pannum ([sandbox-runtime](https://github.com/anthropics/sandbox-runtime)).

Auto mode irukku yenna users **93% permission prompts** accept pannuranga. Second-stage Claude classifier user messages and tool calls mattum paakkum; assistant prose and tool results strip — agent argue panni thaanda mudiyaadhu. Real overeager actions la full pipeline false-negative rate **17%** — Anthropic: "the honest number". 3 consecutive illa 20 total denials ku apram human ku escalate ([Claude Code auto mode](https://www.anthropic.com/engineering/claude-code-auto-mode)). Auto mode recent Claude models ku mattum gated ([Permission modes](https://code.claude.com/docs/en/permission-modes)).

### Hooks dhaan Claude Code la romba portable protocol

About 30 lifecycle events ku handlers; handler stdin la JSON vaangum. Exit 2 = block, stderr model ku pogum. Exit 0 + stdout JSON = allow/deny/ask/defer, tool input rewrite, illa `additionalContext` reminder inject (10,000 characters cap). Exit 1 non-blocking — common bug ([Hooks](https://code.claude.com/docs/en/hooks)). Exit 2 pannra Stop hook agent-a velai panna vekkum; example `pnpm tsc --noEmit 1>&2 || exit 2` — typecheck pass aagra varaikkum turn mudiyaadhu. Naduvula tool call illaama **eight consecutive blocks** ku apram Claude Code Stop hook-a override pannum ([Claude Code best practices](https://code.claude.com/docs/en/best-practices); [Env vars](https://code.claude.com/docs/en/env-vars)). `compact` matcher oda SessionStart hook compaction ku apram context re-inject; `onFailure: "block"` crash aana hook-a fail closed aakkum ([Hooks](https://code.claude.com/docs/en/hooks)). SDK la hooks application process la, "don't consume context" ([Agent loop](https://code.claude.com/docs/en/agent-sdk/agent-loop.md)). ArcNave completion gate (citation validator and tests odra Stop hook), approval gate (PreToolUse), budget notes (injected context) ku idhu natural home.

### Memory, compaction, task lists: disk la irundhu re-inject pannunga, weaker models ku checklists vechukkunga

- CLAUDE.md: working directory la irundhu mela walk, root-first concatenate; subdirectory files on demand; imports max naalu hops; file ku 200 lines ku keezha, yenna "Longer files consume more context and reduce adherence". Auto memory = `MEMORY.md` index plus topic files, first 200 lines illa 25 KB session start la load. Rendum "context, not enforced configuration" ([Memory](https://code.claude.com/docs/en/memory)).
- Auto-compaction ku apram disk la irundhu re-inject: project CLAUDE.md, auto memory, plan, skill descriptions, up to anju recently touched files (5,000 tokens thaandinaa path references), capped skill bodies. Huge output ovvoru summary ku apram context-a refill pannaa, loop illaama thrashing error ([Context window](https://code.claude.com/docs/en/context-window); [How Claude Code works](https://code.claude.com/docs/en/how-claude-code-works)).
- Gateway enforce pannra lower window-a detect panna mudiyaadhu, explicit-a set pannanum ([Model config](https://code.claude.com/docs/en/model-config)) — ArcNave ku vLLM `max-model-len` la irundhu derive.
- Task lists: newer models la `TodoWrite` and Task tools default off, yenna avanga "keep track of multi-step work without a written checklist". Opus 4.7, Sonnet 4.6, Haiku 4.5 and earlier ku on; unknown model IDs opt in pannalaam ([Tools reference](https://code.claude.com/docs/en/tools-reference)). ArcNave la task tool illa; 27B model dhaan Anthropic adha keep pannra case.

### Subagents isolation-um parallelism-um kudukkum, intelligence illa

Subagent ku own prompt, task string, CLAUDE.md, tool definitions mattum; parent history illa, final message mattum return: "The only content you pass from parent to subagent is the Agent tool's prompt string." Nesting 3 levels, concurrency 20 cap. Parent read pannradhukku munnadi Claude Code `<system-reminder>`, turn markers maadhiri fake control tags-a neutralise panni harness marker prepend pannum ([SDK subagents](https://code.claude.com/docs/en/agent-sdk/subagents.md)). Subagents "the same model (or a smaller one)" — parallelism illa fresh eyes, "not a smarter answer". Restricted tool list oda read-only reviewer harness-aala enforce aagum, request mattum illa ([Claude Code best practices](https://code.claude.com/docs/en/best-practices)).

Multi-agent research post (June 13, 2025) ([Multi-agent research system](https://www.anthropic.com/engineering/multi-agent-research-system)): Opus 4 lead + Sonnet 4 subagents internal research eval la single-agent Opus 4-a **90.2%** beat pannuchu; token usage mattume BrowseComp variance la **80%** explain pannudhu; price chat oda about **15× tokens**. Delegated task ku objective, output format, tool and source guidance, boundaries venum — vague briefs duplicated work create pannuchu. Effort scale: simple fact-finding ku oru agent 3–10 calls, comparisons ku 2–4 subagents, complex research ku mattum 10+. Subagents outputs-a files la ezhudhi references anuppanum ("game of telephone" avoid), summaries about **1,000–2,000 tokens** ([Multi-agent research system](https://www.anthropic.com/engineering/multi-agent-research-system); [Effective context engineering](https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents)).

### SDK loop-um engineering posts-um termination, long runs, evals-a define pannudhu

SDK loop: model call → tools run → results feed back → tool calls illaadha reply la stop. Value controls la ([Agent loop](https://code.claude.com/docs/en/agent-sdk/agent-loop.md)): ovvoru run-um typed subtype (`success`, `error_max_turns`, `error_max_budget_usd`, `error_during_execution`, `error_max_structured_output_retries`), ellathulayum cost, usage, turn count, session ID. Turn limits final text-only reply ku oru extra turn count pannanum, illanaa answer illaama mudiyum. Spend response vandha apram dhaan check, so **budget-a oru response plus odra subagents alavu overshoot** pannalaam. Top-level session timeout illa ([Hosting](https://code.claude.com/docs/en/agent-sdk/hosting.md)); sessions conversation-a persist pannum, filesystem-a illa — workspace checkpoints separate concern ([Sessions](https://code.claude.com/docs/en/agent-sdk/sessions.md)).

2026 Managed Agents post: append-only session log, `wake(sessionId)` vazhiya log la irundhu resume aagra stateless harness, `execute(name, input) → string` interface pinnaala disposable sandbox. p50 time-to-first-token about 60% kuranjudhu ([Managed Agents](https://www.anthropic.com/engineering/managed-agents)).

Long-running recipe ([Effective harnesses](https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents)): initializer JSON feature list (ellam failing-a start), progress file, `init.sh`, first commit ezhudhum. Later sessions git log and progress file read, basic end-to-end check, oru feature, user maadhiri verify, commit. Agents `passes` field mattum flip; JSON yenna model adha inappropriate-a overwrite pannra chance kammi. March 2026 follow-up: self-evaluation lenient; separate skeptical evaluator "far easier to tune"; "sprint contracts" work ku munnadi done na enna nu agree pannum. Models improve aaga context resets (Sonnet 4.5 "context anxiety" ku add pannadhu), apram per-sprint QA remove — oru component at a time; ovvoru harness part-um model thaniya enna panna mudiyaadhu nu oru assumption ([Harness design for long-running apps](https://www.anthropic.com/engineering/harness-design-long-running-apps)). Verification: deterministic rules first, visual checks second, LLM judge last; LLM judging "generally not very robust" ([Building agents with the Claude Agent SDK](https://claude.com/blog/building-agents-with-the-claude-agent-sdk)). Evals post (January 9, 2026): real failures la irundhu 20–50 tasks, isolated trials, paths illa outcomes grade, consistency ku pass^k — 75% per-trial = about 42% pass^3. Grader bugs cost: grading fix pannadhum CORE-Bench 42% → 95% ([Demystifying evals](https://www.anthropic.com/engineering/demystifying-evals-for-ai-agents)).

## ArcNave enna adopt, adapt, skip pannanum

Tag: **MA** = model-agnostic harness design (direct-a implement pannalaam, aanaa ArcNave evals la check pannanum); **CS** = Claude-specific (Claude la measure pannadhu illa Claude behaviour oda tied, so Qwen 27B la A/B-test pannaama trust panna koodadhu).

### System prompts and prompting

| Pattern | Tag | Verdict | ArcNave action |
|---|---|---|---|
| Named sections oda oru outer tag; reasons oda rules; oru fallback rule; rationale oda examples ([Opus 5.5 prompt](https://platform.claude.com/docs/en/release-notes/system-prompts/claude-opus-5-5); [Prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices)) | MA | Adopt | 9 flat rules-a sections aakkunga (identity and scope, environment, tools, safety and approval, grounding and citations, output, reminders, fallback), rule ku one-clause reason. About 800–1,500 tokens; eval failures la irundhu mattum grow. |
| Static system prompt; per-turn state labelled reminders-a; reminders harness kitta irundhu nu model ku sollunga ([Modifying system prompts](https://code.claude.com/docs/en/agent-sdk/modifying-system-prompts)) | MA | Adopt | Budget notes, Web toggle state, workspace file list, skill catalog, MEMORY.md-a tool results ku apram append aagra reminder block ku move pannunga — vLLM prefix cache warm-a irukkum. |
| Tool procedure tool descriptions la, prompt la illa (git Bash description la) | MA | Adopt | Per-tool rules (read ku badhila view_pages eppo, approval flow) descriptions ku move. |
| Custom prompt safety and tool guidance-a re-supply pannanum | MA | Adopt | Puthu prompt-a preset known categories ku against audit: tool usage, safety, scope, verification. |
| Third-person voice ("ArcNave does X") | CS | Adapt | Optional; Qwen la "You…" ku against A/B. Open models ku matter pannum nu evidence illa. |
| CRITICAL/MUST soften; "if in doubt use tool" drop; self-verify lines drop | CS | Adapt | Anthropic maadhiri calm-a start, aanaa hard rules ku firmer illa repeated cues-a Qwen la test; smaller models ku venum-aa irukkalaam. |
| Documents first, query last; `<quotes>` la quote-then-answer | MA | Adopt | Textbook RAG ku fit: question ku munnadi retrieved chunks, explain ku munnadi cited lines quote. |
| `<investigate_before_answering>`, reversibility, overengineering, parallel-calls, cleanup snippets | MA | Adapt | Reversibility and investigate snippets ippove port; parallel calls-a Qwen la measure. |
| Thinking-off mitigation ("a brief sentence first… say so if no tool fits") ([Prompting Claude Opus 5](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-opus-5)) | CS | Adapt | vLLM parsers la Qwen text-tool-call leaks ku against test panna cheap. |
| Output styles, effort levels, prefill bans, `reasoning_extraction` | CS | Skip | Claude API features; Qwen oda own thinking toggle-a map pannunga. |

### Skills

| Pattern | Tag | Verdict | ArcNave action |
|---|---|---|---|
| Spec frontmatter mattum; non-spec keys `metadata` keezha ([agentskills.io specification](https://agentskills.io/specification)) | MA | Adopt | `depends`-a `metadata: {arcnave-depends: "…"}` aa rewrite; CI la `skills-ref validate`. |
| Description = enna pannum + eppo + sibling skills-a name pannra exclusions ([docx SKILL.md](https://raw.githubusercontent.com/anthropics/skills/main/skills/docx/SKILL.md)) | MA | Adopt | "Load when…" trigger mattum cover pannudhu. Capability first, trigger words, "Not for X; use pdf-report" style exclusions (pdf-report vs docx-writer, chart vs xlsx-analysis, research vs neet-solver). |
| Undertriggering counter panna pushy descriptions ([skill-creator SKILL.md](https://raw.githubusercontent.com/anthropics/skills/main/skills/skill-creator/SKILL.md)) | CS | Adapt | Evvalavu assertive nu decide pannradhukku munnadi 20-query, 60/40, 3-run loop la Qwen trigger rate measure. |
| `load_skill`: enum name, `<skill_content>` wrapper, skill dir, resource list, eager reads illa, dedupe ([agentskills.io client guide](https://agentskills.io/client-implementation/adding-skills-support.md)) | MA | Adopt | Tool ku direct implementation changes. |
| Skill content masking la irundhu exempt; compaction ku apram re-inject, capped (5k per skill / 25k total) ([Claude Code skills](https://code.claude.com/docs/en/skills)) | MA | Adopt | Loaded bodies-a tag pannunga, observation masking skip pannum; summary compaction ku apram head re-attach. |
| Gotchas, copyable checklist, validator script, validate-fix-repeat, create/edit/read routing | MA | Adopt | 13–22-line bodies ku main upgrade, especially docx-writer, pptx-deck, xlsx-analysis, pdf-report. Ovvoru validator ku-um `recalc.py` JSON-report shape copy. |
| Render-and-inspect visual QA | MA | Adapt | Deployed Qwen build ku reliable vision irundhaa mattum; illanaa script checks (overflow, placeholder grep, XSD). |
| Pre-installed dependencies, runtime fetch illa ([Platform overview](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/overview)) | MA | Adopt | Offline rule oda match; packages `compatibility` la list. |
| Project skills trust-gate; unavailable skills hide | MA | Adopt | `arcnave-depends` target illa tools missing aana skill-a hide. |
| Claude Code extras (`context: fork`, `hooks`, `$ARGUMENTS`, `` !`cmd` ``) | CS | Skip | Ideas mattum borrow; frontmatter portable-a irukkanum. |

### Tools

| Pattern | Tag | Verdict | ArcNave action |
|---|---|---|---|
| what/when/when-not/params/caveats oda 3–4+ sentence descriptions ([Define tools](https://platform.claude.com/docs/en/agents-and-tools/tool-use/define-tools)) | MA | Adopt | 13-ayum rewrite; read/view_pages/check_page and grep/bash-grep boundaries clear-a ezhudhunga. |
| Overlapping tools-a `action` pinnaala consolidate | MA | Adapt | check_page-a view_pages la merge illa boundary sharpen; evals la tool-selection error rate vechu decide. |
| Example calls (`input_examples` analogue) | CS | Adapt | view_pages, run_subagent, wide_research, confirm_action descriptions la 1–3 inline examples; invalid-argument rate measure. |
| Schema-constrained decoding (`strict` analogue) | MA | Adopt | Tool parser support pannaa tool arguments ku vLLM guided JSON enable. |
| Line-numbered duplicate errors oda exact-unique `str_replace` edit, `replace_all`, read-before-edit, UTF-8 guard ([Text editor tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/text-editor-tool); [Tools reference](https://code.claude.com/docs/en/tools-reference)) | MA | Adopt | Loop detection ku-um feed pannum (repeated identical failed edits). |
| Line numbers, offset/limit, PARTIAL notice oda Read; bash timeouts 120/600 s, spill-to-file, failure la head-and-tail; glob cap 100; errors empty success maadhiri disguise aaga koodadhu | MA | Adopt | Caps-a Qwen window ku scale (e.g. 25K ku badhila result ku about 8–10K tokens). |
| `response_format` concise/detailed; IDs ku badhila names | MA | Adopt | grep, glob, wide_research, view_pages la; printed-page labels return. |
| Contiguous results, apram harness notes, skip aana calls ku "Not executed" result; read-only parallel, mutating sequential ([Parallel tool use](https://platform.claude.com/docs/en/agents-and-tools/tool-use/parallel-tool-use)) | MA | Adopt | Qwen chat template consecutive `role: tool` messages-a clean-a render pannudha nu check. |
| Fetches ku URL provenance ([Web fetch tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-fetch-tool)) | MA | Adopt | Web toggle on la wide_research ku; proxy allowlist-a complement pannum. |
| Old tool results big chunks la clear, costly tools exempt; byte-stable tool list ([Context editing](https://platform.claude.com/docs/en/build-with-claude/context-editing)) | MA | Adopt | ArcNave observation masking tune (last 3–5 keep, clear-at-least floor). |
| Tool search / deferred loading | CS | Skip | 13 tools ku thevai illa; about 20 thaandinaa illa MCP add pannaa revisit. |
| Programmatic tool calling | CS | Skip | wide_research, run_subagent already intermediates-a context ku veliya vekkudhu. |
| Think tool | CS | Adapt | Qwen policy-heavy chains la non-thinking mode la odinaa mattum test. |

### Harness and settings

| Pattern | Tag | Verdict | ArcNave action |
|---|---|---|---|
| Hard rules harness code la, prose la illa ([Claude Code best practices](https://code.claude.com/docs/en/best-practices)) | MA | Adopt | Citations, exercise exclusion, offline mode, approval gate-a validators and hooks la enforce; prompt explain mattum pannum, enforce illa. |
| Deny → ask → allow; unbypassable ask tier; fixed critical-path list; protected paths ([Permissions](https://code.claude.com/docs/en/permissions); [Permission modes](https://code.claude.com/docs/en/permission-modes)) | MA | Adopt | Delete/send gate formalise; harness config, skills, MEMORY.md-a agent writes la irundhu protect. |
| Command regex = gate, OS sandbox = boundary | MA | Adopt | bwrap-a security boundary-a vechukkunga; bash-pattern rules mattum nambaadheenga. |
| Sandbox hardening: credentials ku denyRead, root la hooks and rc files writes deny, private-IP refusal, fail-if-unavailable ([Sandboxing](https://code.claude.com/docs/en/sandboxing); [sandbox-runtime](https://github.com/anthropics/sandbox-runtime)) | MA | Adopt | bwrap profile and proxy ku add. npm `sandbox-runtime` reuse no-heavy-dependencies rule oda conflict; design-a copy pannunga. |
| Hook protocol (JSON stdin, exit 2 blocks, JSON decisions, fail-closed option) ([Hooks](https://code.claude.com/docs/en/hooks)) | MA | Adopt | PreToolUse (gate), PostToolUse (audit log), Stop (completion gate), PreCompact/SessionStart-compact (state restore) implement. |
| Stop-hook block cap (8) | MA | Adopt | Completion gate weak model-a endless loop la maatti vekkaama thadukkum. |
| Denial counters: 3 consecutive / 20 total → escalate ([Claude Code auto mode](https://www.anthropic.com/engineering/claude-code-auto-mode)) | MA | Adopt | Loop detection ku add; ovvoru denial-um nudge oda feed back, apram ask_user call. |
| LLM permission classifier (auto mode) | CS | Skip | Claude ku gated, anga kooda 17% FNR; students ku fixed allowlist plus approval safer. |
| Ovvoru exit la-um cost, turns, ID oda typed termination (success / max_turns / max_budget / error) ([Agent loop](https://code.claude.com/docs/en/agent-sdk/agent-loop.md)) | MA | Adopt | Trajectory logs la ad-hoc stop states-a replace. |
| Final turn reserve; ovvoru call ku munnadi budget check, subagents kooda | MA | Adopt | 100% hard stop final answer ku room vidanum, 90% note adha sollanum. |
| 50/75/90% la budget notes | CS | Adapt | Context anxiety (early wrap-up) Sonnet 4.5 la paathadhu ([Harness design for long-running apps](https://www.anthropic.com/engineering/harness-design-long-running-apps)); Qwen la premature-finish rate ku against A/B. |
| Compaction disk la irundhu MEMORY.md, plan, 5 recent files, skill heads re-inject; thrash detection; explicit window ([Context window](https://code.claude.com/docs/en/context-window)) | MA | Adopt | Structured summary template; window vLLM `max-model-len` la irundhu set. |
| MEMORY.md capped (200 lines / 25 KB), index plus topic files ([Memory](https://code.claude.com/docs/en/memory)) | MA | Adopt | Loader la cap enforce. |
| Older illa unknown models ku task-list tool ([Tools reference](https://code.claude.com/docs/en/tools-reference)) | CS | Adopt | TodoWrite-style tool illa JSON task file add; Anthropic exactly indha model class ku on la vechirukku. |
| Subagent contract: brief schema, 1–2k-token return, files by reference, depth and concurrency caps, control-tag scan ([SDK subagents](https://code.claude.com/docs/en/agent-sdk/subagents.md); [Multi-agent research system](https://www.anthropic.com/engineering/multi-agent-research-system)) | MA | Adopt | Concurrency 20 illa, vLLM throughput allow pannra alavu (e.g. 3–5). |
| Delegation ku effort-scaling table | CS | Adapt | Thresholds Claude-measured; shared local GPU la 15× token cost romba worse. |
| Completion gate ku separate skeptical grader; deterministic checks first ([Harness design for long-running apps](https://www.anthropic.com/engineering/harness-design-long-running-apps); [Building agents with the Claude Agent SDK](https://claude.com/blog/building-agents-with-the-claude-agent-sdk)) | MA | Adopt | Order: tests and citation validator → file and state checks → agent prose strip panni tool calls and state mela LLM judge. |
| JSON feature list, progress file, init script, session-start routine ([Effective harnesses](https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents)) | MA | Adapt | Multi-session jobs (reports, decks) ku mattum. |
| Append-only session log, stateless loop, `execute` pinnaala sandbox ([Managed Agents](https://www.anthropic.com/engineering/managed-agents)) | MA | Adapt | Trajectory log-a source of truth aakkunga, crash aana loop resume aagum; sessions files persist pannaadhu, so workspace checkpoints add. |
| Evals: 20–50 real-failure tasks, isolated trials, transcripts la irundhu outcome grading, pass^k, one-at-a-time ablation ([Demystifying evals](https://www.anthropic.com/engineering/demystifying-evals-for-ai-agents)) | MA | Adopt | ArcNave 3-run noise rule-a extend pannum; ovvoru harness feature-um (loop detection, notes, gate) separate-a ablate. |
| Layered settings merge, trust-gated project keys ([Settings](https://code.claude.com/docs/en/settings)) | MA | Adapt | ArcNave ku pala config scopes vandhaa mattum. |
| Plan mode, output styles, checkpoint rewind UI | CS/MA | Skip for now | Student-facing agent ku low value; core stable aana apram revisit. |

### Anthropic sources enga disagree pannudhu

| Topic | Oru source solradhu | Innoru source solradhu | ArcNave ku resolution |
|---|---|---|---|
| Skill precedence | Project skills user skills-a override pannum ([agentskills.io client guide](https://agentskills.io/client-implementation/adding-skills-support.md)) | Personal project-a beat pannum ([Claude Code skills](https://code.claude.com/docs/en/skills)) | Onna pick panni shadowing log pannunga; shipped skill set ku project-over-user suit. |
| Description voice | Eppovum third person ([Skills best practices](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices)) | Imperative "Use this skill when…", pushy ([agentskills.io optimizing descriptions](https://agentskills.io/skill-creation/optimizing-descriptions.md); shipped document skills) | Shipped practice jeyikkum: capability, apram "Use when…", apram "Do NOT use for…"; triggering measure. |
| Emphasis | ALL-CAPS obsolete; MUST soften ([Claude Code best practices](https://code.claude.com/docs/en/best-practices)) | Memory tool ALL-CAPS lines auto-inject pannudhu ([Memory tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/memory-tool)); skill iteration "MUST" add pannalaam ([Skills best practices](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices)) | Opus 5.5 prompt maadhiri konjam hard lines ku mattum caps; meedhiya test. |
| Self-verification | Criteria ku against self-check kelunga ([Prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices)) | Self-evaluation lenient, separate evaluator use pannunga ([Harness design for long-running apps](https://www.anthropic.com/engineering/harness-design-long-running-apps)); Opus 5 la own work verify panna subagents vendaam ([Prompting Claude Opus 5](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-opus-5)) | Verification harness velai (gate and grader), generator prompt velai illa. |
| Task lists | Structured state files windows across help pannum ([Prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices)) | Newer models la Todo tool disabled ([Tools reference](https://code.claude.com/docs/en/tools-reference)) | Model-dependent; Qwen ku onnu vechukkunga. |
| Resets vs compaction vs log | Sonnet 4.5 ku context resets compaction-a beat pannum ([Harness design for long-running apps](https://www.anthropic.com/engineering/harness-design-long-running-apps)) | On-demand compaction recommend ([Compaction overview](https://platform.claude.com/docs/en/build-with-claude/compaction)); irreversible compaction avoid panni log-a query pannunga ([Managed Agents](https://www.anthropic.com/engineering/managed-agents)) | Compact pannunga, aanaa full log disk la vechukkunga — adhula irundhu context rebuild pannalaam. |
| Think tool | Policy-heavy chains ku recommended (Mar 2025) | Most cases la extended thinking preferred (Dec 2025 update) ([Think tool](https://www.anthropic.com/engineering/claude-think-tool)) | Qwen thinking mode-a poruthu. |
| Think-tool numbers | Table 0.584 vs 0.332 | Prose 0.570 vs 0.370 ([Think tool](https://www.anthropic.com/engineering/claude-think-tool)) | Effect size approximate-a treat pannunga. |
| Reference TOC threshold | 100 lines ku mela ([Skills best practices](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices)) | 300 lines ku mela ([skill-creator SKILL.md](https://raw.githubusercontent.com/anthropics/skills/main/skills/skill-creator/SKILL.md)) | 100 use pannunga; cost illa. |
| Scaffolding philosophy | Structure add: sprints, evaluators, resets (2025) | Harness strip panni model mela lean (Apr 2026) ([Harnessing Claude's intelligence](https://claude.com/blog/harnessing-claudes-intelligence)) | Contradiction illa, model capability dependency; Qwen la ablate. |

### Meedham irukkra gaps

- **Unpublished**: `claude_code` preset text and token length, auto-mode classifier prompt, multi-agent LLM-judge prompt, long-running evaluator prompts.
- **Research read pannala**: on-demand compaction page, skills quickstart and cookbook, skills repo `spec/agent-skills-spec.md`, dynamic workflows and loop engineering pathi 2026 posts.
- **Guidance illa**: OpenAI-format `role: tool` messages, open-model chat templates — result-ordering advice-a Qwen template ku against direct-a check pannanum.
- **Unverified**: pdf skill `FORMS.md` vs `forms.md` casing, truncated pptx file list.
- **Romba mukkiyam**: **endha official source-um indha patterns-a non-Claude model la report pannala**. Ovvoru quantitative claim-um (tool-search accuracy, input-examples gains, multi-agent uplift, 84% sandbox prompt reduction, think-tool scores) decision ku munnadi ArcNave side la measure pannanum.
- **Windows**: Claude Code sandbox native Windows la unsandboxed, so Windows development laptop ku Anthropic design la answer illa; bwrap boundary Linux/vLLM host la mattum.

## Conclusion

Pattern: responsibility migrate aagudhu. Early posts intelligence-a scaffolding la vechanga; 2026 posts adha strip pannudhu, Claude ku thevai illa. Ella version-layum survive aanadhu deterministic layer: permission order, sandbox, hooks, typed termination, contiguous tool results, disk la irundhu re-injection, outcome-graded evals. ArcNave model andha trajectory oda end-a vida beginning ku pakkam. So durable harness layer-a almost verbatim copy pannunga, Anthropic remove panna scaffolding-a (task lists, firmer cues, structured state files, separate grader) vechukkunga, Qwen ablation adhu help pannala nu kaattinaa mattum ovvonnaa retire pannunga. Scaffolding remove pannradhu correct method, aanaa endha piece-a remove pannalaam nu evidence Claude la irundhu dhaan.

Highest-leverage work cheap, perumbaalum prompt ku veliya — aaru changes: (1) 13 tool descriptions and error strings rewrite; (2) ettu skills ku gotchas, validators, verify loops, spec-valid frontmatter; (3) `load_skill` ku enum and masking exemption; (4) reminder channel and task tool; (5) completion gate-a Stop-hook-style deterministic check + prose-blind grader; (6) typed terminal reasons log. Ovvoru change-um existing eval loop oda map aagudhu (`arcnave eval`, `compare`, 3-run noise rule), so Claude results Qwen ku apply aagum nu assume pannaama ovvoru step-ayum measure pannalaam.
