# Agent memory and self-written / self-improving skills: how other products and research systems do it (comparison with Perplexity Brain, Nov 2026)

Notes compiled 2026-11-26. Anthropic pages were read from the project's local mirror `D:\arcnave\docs\reference\anthropic-raw` (Claude Code docs captured 2026-11-25; platform docs, skills repo and engineering posts from the same mirror); the URLs given are the live originals of those pages. Everything else was read on the web on 2026-11-26.

## Baseline for comparison: what Perplexity Brain's self-improving skills do

### Takeaway
Brain runs a four-stage loop (evidence, reflection, verification, activation) that writes and edits SKILL-style instructions, not model weights. Personal skills are checked by deterministic rules plus a sampled LLM judge. Built-in (shared) skills are checked by paired replay of held-out failure scenarios, and an engineer must approve the pull request before a change ships. It is the most fully documented production self-improving-skill pipeline found.

### Cited Findings
- Brain writes and refines "skills" (reusable instructions plus optional scripts) from user sessions. Personal skills serve one user; built-in skills are shared and updated from aggregate evidence. Changes touch instructions and context, not model weights. — [Perplexity: Self-improving skills](https://www.perplexity.ai/en-GB/hub/blog/self-improving-skills)
- The loop has four stages. (1) Evidence: the harness logs skill-load events and links skills to frustration or breakage reports. (2) Reflection: a background "improvement agent" reads full trajectories and proposes an update or abstains. (3) Verification. (4) Activation. — [Perplexity](https://www.perplexity.ai/en-GB/hub/blog/self-improving-skills)
- Rules for personal skills:
  - A new skill needs "two independent occurrences of the same reusable behaviour"; an update needs one grounded occurrence.
  - Each run makes at most one change per skill, as a proposal with its reasoning and evidence.
  - Deterministic checks test format and applicability, and an LLM judge audits a sample of proposals.
  - Each user has a cap of 10 auto-created skills; at the cap, a new one means retiring an old one.
  - Eligibility and the captured skill version are checked again before activation.
  — [Perplexity](https://www.perplexity.ai/en-GB/hub/blog/self-improving-skills)
- Rules for built-in skills:
  - Evidence comes from sanitised sessions, with credentials, secrets, attached files and media stripped.
  - A scenario agent builds self-contained failure tests that run without connectors or sign-in.
  - A weekly reflection job targets failures that recur across sessions, and the improvement agent does not see the held-out scenarios.
  - Paired replay: every test must pass with the new skill and at least one must fail with the old one. Control sessions are replayed to catch regressions.
  - The result goes out as a PR that an engineer must approve.
  — [Perplexity](https://www.perplexity.ai/en-GB/hub/blog/self-improving-skills)
- Reported results (Perplexity's own numbers, not third-party):
  - 80,000+ personal skills for 20,000+ users (1 Aug–14 Nov 2026), and 100,000+ automatic updates to 30,000+ skills (4 Sep–14 Nov).
  - In an 8-week randomised test, 72.9% of treated users got a new skill vs 6.5% of controls. Skill loading in user-started chats rose from 13% to 53%.
  - Tool-call failures fell 11% (about 7% excluding background runs), and medium/high dissatisfaction fell 7.6%, with no measurable change in cost or latency.
  - On SkillLearnBench, success rose from 43.8% to 62.5% (16 paired instances).
  — [Perplexity](https://www.perplexity.ai/en-GB/hub/blog/self-improving-skills)
- Governance: personal improvement is on by default for eligible users (US Max) and can be turned off. The Plugins tab lists Brain-authored skills with enable/disable. The personal improvement agent has no internet or connector access. — [Perplexity](https://www.perplexity.ai/en-GB/hub/blog/self-improving-skills)
- A companion post covers Brain's self-improving memory (a context graph reviewed on a schedule). Press coverage reports early internal figures of +25% answer correctness on tasks seen before and +16% recall. — [Perplexity: self-improving memory for agents](https://hub-prod.perplexity.ai/hub/blog/self-improving-memory-for-agents); [Decrypt](https://decrypt.co/371584/perplexity-ai-agent-brain)

### Inferences
- Brain's verification for personal skills (format checks plus a sampled LLM judge) is much weaker than for built-in skills (held-out replay plus human PR review). Personal skills, the ones written from one user's possibly untrusted sessions, ship without a per-change human check.

### Gaps
- The skills post does not describe rollback/version history for personal skills, or any specific defence against prompt injection planted in session content. Not found.

## Anthropic Claude: Agent Skills, skill-creator, memory (claude.ai, Claude Code, API memory tool, Managed Agents memory stores), self-authoring guidance and safeguards

### Takeaway
Anthropic ships the parts (the SKILL.md format with progressive disclosure, an eval-driven skill-creator, file-based memory in four products) but keeps a human in the loop. Skills are written with Claude in a human-reviewed eval loop. Memory is plain, user-editable files or user-visible topics. Auto-improvement of skills is stated as a future aim, not a shipped feature. Anthropic's documented safeguards are trust/audit of skill sources, path validation, size caps, expiry, sensitive-data filtering, version history with redaction, and read-only mounts.

### Cited Findings
**Agent Skills format and progressive disclosure**
- A skill is a folder with `SKILL.md` (YAML `name` + `description`, then instructions) plus optional files. Loading has three levels:
  - Level 1: metadata is always loaded, about 100 tokens per skill.
  - Level 2: the SKILL.md body loads when the skill triggers (under 5k tokens).
  - Level 3+: bundled files load only when read, and scripts run via bash so only their output enters context.
  — [Claude Docs: Agent Skills overview](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/overview)
- `name` is at most 64 characters. In Claude Code the combined `description` + `when_to_use` text is cut at 1,536 characters in the skill listing. `disable-model-invocation: true` stops Claude loading a skill by itself (for side-effect workflows like deploy). — [Agent Skills overview](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/overview); [Claude Code: Skills](https://code.claude.com/docs/en/skills)
- The same format is now used by OpenAI Codex: `SKILL.md`, name + description + path loaded first, full file read only when chosen, and an `agents/openai.yaml` `allow_implicit_invocation: false` switch. — [OpenAI Codex: Agent Skills](https://developers.openai.com/codex/skills)

**How Anthropic says skills should be created and improved**
- Anthropic's advice is evaluation-driven development:
  1. Find the gaps.
  2. Build three scenarios.
  3. Measure a no-skill baseline.
  4. Write minimal instructions.
  5. Iterate against the baseline.
  "There is not currently a built-in way to run these evaluations." — [Skill authoring best practices](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices)
- The "Claude A / Claude B" method: one Claude instance helps a human write the skill, and a fresh instance with the skill loaded is watched on real tasks. The human brings what they observe back to Claude A. — [Skill authoring best practices](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices)
- The skill-creator skill's loop is draft → test prompts → spawn with-skill and baseline runs → grader subagent → `aggregate_benchmark` → human review → rewrite. Results are organised per iteration.
  - The benchmark reports pass rate, time and tokens (mean ± stddev and delta).
  - A human reviews outputs in an HTML viewer, and feedback is saved to `feedback.json`.
  - There is an optional blind A/B comparator.
  — [anthropics/skills: skill-creator SKILL.md](https://github.com/anthropics/skills/blob/main/skills/skill-creator/SKILL.md)
- Skill-creator's description optimizer works like this:
  - It uses 20 trigger queries (8–10 should-trigger and 8–10 should-not-trigger "near-misses"), reviewed by the user.
  - The set is split 60% train / 40% held-out test, and each query runs 3 times.
  - It iterates up to 5 times, and `best_description` is "selected by test score rather than train score to avoid overfitting."
  — [skill-creator SKILL.md](https://github.com/anthropics/skills/blob/main/skills/skill-creator/SKILL.md)
- Skill-creator's improvement guidance: "Generalize from the feedback" and avoid "fiddly overfitty changes, or oppressively constrictive MUSTs". "Keep the prompt lean", reading transcripts and not just final outputs. A "Principle of Lack of Surprise" bars malware and misleading skills. — [skill-creator SKILL.md](https://github.com/anthropics/skills/blob/main/skills/skill-creator/SKILL.md)
- Agents writing their own skills is stated as a future aim: "we hope to enable agents to create, edit, and evaluate Skills on their own, letting them codify their own patterns of behavior into reusable capabilities." — [Anthropic Engineering: Equipping agents for the real world with Agent Skills](https://www.anthropic.com/engineering/equipping-agents-for-the-real-world-with-agent-skills)
- Claude Code `/doctor prompt-audit` checks CLAUDE.md, rules, skills, commands and subagents for outdated instructions, references to missing files, and contradictions. This is a documented anti-rot tool, run by the user. — [Claude Code: memory](https://code.claude.com/docs/en/memory)

**Memory**
- Claude Code has two memory layers. CLAUDE.md is human-written and loaded every session (target under 200 lines). Auto memory is notes Claude writes itself "based on your corrections and preferences". Both are context, "not enforced configuration"; to block an action, use a PreToolUse hook. — [Claude Code: How Claude remembers your project](https://code.claude.com/docs/en/memory)
- How Claude Code auto memory works:
  - Notes have four `type`s: user, feedback, project, reference.
  - It skips anything derivable from the code or already in CLAUDE.md.
  - Memory is stored per git repo in `~/.claude/projects/<project>/memory/`, with a `MEMORY.md` index plus topic files.
  - Only the first 200 lines / 25KB of `MEMORY.md` load at session start. Near the limit, Claude Code reminds Claude to "merge or drop stale entries".
  - A `modified` timestamp is written into the frontmatter.
  - Memory is machine-local, on by default, and can be turned off (`autoMemoryEnabled`, `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`).
  - Files are "plain markdown you can edit or delete at any time" via `/memory`.
  — [Claude Code: memory](https://code.claude.com/docs/en/memory)
- claude.ai memory:
  - It saves "individual topics as you chat, rather than summarizing conversations after they end".
  - Each project has its own memory.
  - Users can view, edit and delete topics, pause or reset memory, turn memory off per chat, or use incognito chats.
  - Sensitive topics (health, religion, politics, etc.) are excluded by default and opt-in. Government IDs, criminal history, financial account numbers and immigration status are never saved.
  - Deleting a chat does not remove the memories made from it.
  — [Claude Help: chat search and memory](https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context)
- API memory tool (`memory_20250818`):
  - It runs client-side: Claude requests file operations under `/memories`, and your app executes them.
  - The API auto-injects a "MEMORY PROTOCOL" (view memory first, record progress, "ASSUME INTERRUPTION").
  - Listed security duties: strip sensitive information, cap file sizes, "periodically delete memory files that haven't been accessed in a long time", and validate every path against traversal (`../`, URL-encoded `%2e%2e%2f`).
  — [Claude Docs: Memory tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/memory-tool)
- Managed Agents memory stores:
  - Every mutation creates an immutable `memver_` version that records `created_by` (session, API or user actor). This gives an audit trail, point-in-time rollback and redaction ("for leaked secrets, PII, or user-deletion requests").
  - Attachments can be `read_only`, enforced at the filesystem level on cloud mounts, with at most 8 stores per session (e.g. a read-only shared store plus a read-write per-user store).
  - Updates support optimistic concurrency.
  - Warning: "Never store credentials... a key written once is replayed into every later session".
  — [anthropics/skills: managed-agents-memory.md](https://github.com/anthropics/skills/blob/main/skills/claude-api/shared/managed-agents-memory.md)

**Safeguards for skills**
- "Use Skills only from trusted sources." Audit all bundled files for unexpected network calls or file access. "Skills that fetch data from external URLs pose particular risk, as fetched content might contain malicious instructions". Malicious skills can lead to data exfiltration. — [Agent Skills overview](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/overview)

### Inferences
- Anthropic's self-learning is file-based and inspectable, like Brain's, but each Anthropic product keeps the write-and-approve step human-visible: user-editable memory files, a human-reviewed eval viewer, versioned memory with redaction. Brain's personal loop auto-activates verified changes.
- The skill-creator's held-out train/test split and baseline comparison is the Anthropic counterpart to Brain's held-out scenarios and paired replay. Anthropic applies it to triggering descriptions automatically, but to skill bodies only with human review.
- Comparison of the documented methods:

| System | Creates | Updates | Verifies | Governs |
|---|---|---|---|---|
| Perplexity Brain (personal) | auto, after 2 independent occurrences | 1 change/skill/run, as a proposal | deterministic checks + sampled LLM judge | on by default, can be turned off; 10-skill cap; enable/disable in Plugins tab |
| Perplexity Brain (built-in) | from aggregated sanitised failures | weekly | held-out scenarios, paired replay, control replays | engineer PR approval |
| Claude skill-creator | Claude + human interview | iteration loop | with/without-skill runs, grader, benchmark, blind A/B; description 60/40 split | human reviews each iteration |
| Claude Code auto memory | Claude, from corrections | Claude edits/merges | none automatic (size reminders only) | plain files, `/memory`, toggle, `/doctor prompt-audit` |
| claude.ai memory | Claude, per topic while chatting | continuous | "safeguards and evaluations" (unspecified) | view/edit/delete, pause/reset, incognito, sensitive-topic opt-in |
| Claude API memory tool | Claude via tool | Claude via tool | developer's handler | developer: path checks, caps, expiry, PII stripping |
| Managed Agents memory stores | agent or host | versioned | none built in | immutable versions, rollback/redact, read_only mounts |
| OpenAI Codex skills | `$skill-creator` with user | user/agent | not documented in sources read | implicit-invocation switch |

### Gaps
- No Anthropic page found that documents Claude automatically creating or updating SKILL.md files with no human in the loop (as of the 2026-11-25 mirror), or a direct Anthropic statement on prompt injection writing into Claude Code auto memory specifically.
- The Claude Code session lists a "consolidate-memory" skill ("merge duplicates, fix stale facts, prune the index") and an "import-memory" skill (imported content "treated as data"). No public doc page for either was read, so they are not cited as findings.
- claude.ai says "We apply safeguards and conduct evaluations to memory" but gives no details.

## OpenAI, Google and others

### Takeaway
ChatGPT and Gemini have consumer memory (saved facts plus synthesis from past chats) with view/edit/delete, temporary chats and toggles, but no self-improving skill loop documented in the sources found. OpenAI Codex adopted the SKILL.md skill format and a user-driven skill-creator.

### Cited Findings
- ChatGPT memory:
  - It has an "improved memory" with a continually updated memory summary synthesised from past chats, plus legacy "saved memories" (facts the user asked it to keep) and "Reference chat history".
  - Deleting a memory does not delete the source chat, and vice versa.
  - Temporary Chats neither use nor create memories.
  - Deleted saved-memory logs may be kept up to 30 days for safety/debugging.
  - Improved memory is disabled by default in regulated enterprise workspaces, and the rollout was still in progress at the time of these pages.
  — [OpenAI Help: Memory FAQ](https://help.openai.com/en/articles/8590148-memory-faq) (several page versions appeared in search results; details may differ by account)
- Codex skills: `$skill-creator` in the CLI/IDE asks what the skill does and when it should trigger. It defaults to instruction-only skills. Skills live in `~/.codex/skills`. A sample skill-creator is in the openai/codex repo. — [OpenAI Codex: Create a skill](https://developers.openai.com/codex/skills/create-skill); [Codex skills](https://developers.openai.com/codex/skills)
- Gemini:
  - "Saved info" (user-entered) plus personalisation from past chats.
  - Google renamed "past chats" to "memory" in March 2026 and added memory import from other AI apps.
  - Turning the toggle off stops new memories but does not delete old ones.
  - Memory is not available in Gems or Live chats.
  - Past-chat personalisation reached free users in Feb 2026.
  — [Google Help: memory of past Gemini chats](https://support.google.com/gemini/answer/16598469?hl=en-GB); [Google Help: Save info and reference past chats](https://support.google.com/gemini/answer/16413516); [Google blog: Temporary Chats and personalization](https://blog.google/products/gemini/temporary-chats-privacy-controls/); [9to5Google, 2026-02-26](https://9to5google.com/2026/02/26/gemini-past-chats-free/)

### Inferences
- Among the big assistants, memory is user-fact personalisation. Procedural self-improvement (skills that rewrite themselves from failures) is documented publicly only by Perplexity Brain among the products found. Gems are user-authored instructions, not self-written.

### Gaps
- No primary OpenAI or Google source found describing automatic skill creation or improvement from usage.
- No 2026 source read on Gems' instruction governance.
- The full current text of OpenAI's Memory FAQ was not fetched (search snippets only).

## Research systems and 2026 empirical work: quality, failure modes, skill rot, evaluation

### Takeaway
Early research (Voyager, Reflexion, ExpeL, AWM, SkillWeaver) shows that self-built skill or insight libraries help when there is a grounded verifier (environment feedback, execution, success signals). 2026 studies are much more sceptical:
- Self-generated skills give about zero or negative benefit cold-start (SkillsBench).
- Evolved skills are unstable, drift and clutter, and are often beaten by raw trajectories (SkillEvolBench).
- More than 99% of real SKILL.md files have "smells" that rarely go away.
- Even relevant curated skills hurt on some configurations.

### Cited Findings
- **Voyager** (Wang et al., May 2023) has three parts: an automatic curriculum, an ever-growing library of executable code skills, and iterative prompting that uses environment feedback, execution errors and self-verification. In Minecraft it got 3.3x more unique items and reached tech-tree milestones up to 15.3x faster. — [arXiv:2305.16291](https://arxiv.org/abs/2305.16291)
- **Reflexion** (Shinn et al., 2023): verbal self-reflections on task feedback are stored in an episodic memory buffer and reused on later trials. It reports 91% pass@1 on HumanEval. — [arXiv:2303.11366](https://arxiv.org/abs/2303.11366)
- **ExpeL** (Zhao et al., Aug 2023) gathers experiences across training tasks and extracts natural-language insights from success/failure comparisons, then recalls insights and past successful trajectories at inference. — [arXiv:2308.10144](https://arxiv.org/abs/2308.10144)
- **Agent Workflow Memory** (Wang, Mao, Fried, Neubig, Sep 2024) induces reusable workflows from past trajectories, offline or online, and gives them to the agent. It reports +24.6% and +51.1% relative success on Mind2Web and WebArena. — [arXiv:2409.07429](https://arxiv.org/abs/2409.07429)
- **SkillWeaver** (Zheng et al., Apr 2025): web agents discover skills on a new site, practise them, and distil them into "robust APIs" in a growing library. It reports +31.8% relative success on WebArena and +39.8% on real sites. APIs from strong agents improve weaker agents by up to 54.3%. — [arXiv:2504.07079](https://arxiv.org/abs/2504.07079)
- **SkillsBench** (Li et al., Feb 2026; NeurIPS 2026 poster): curated skills raise average pass rate by about 16 pp, but 16–18 of 84 tasks regress. Self-generated skills give negligible or negative benefit (net −1.3 pp in the NeurIPS version) across 7 agent-model setups. The authors conclude models cannot reliably write the procedural knowledge they benefit from reading. Numbers differ between arXiv v1 and the NeurIPS listing. — [arXiv:2602.12670](https://arxiv.org/abs/2602.12670); [NeurIPS 2026 poster](https://neurips.cc/virtual/2026/poster/139353)
- **SkillEvolBench** (Lei et al., 22 May 2026) has 180 tasks in 6 environments; agents learn a skill library on acquisition tasks and are tested frozen on context shift, adversarial shortcuts and composition. Findings:
  - Agents "often adapt locally but rarely form robust reusable skills".
  - Gains are unstable at frozen deployment.
  - Raw-trajectory reuse often beats distilled skills, because abstraction throws away useful cues.
  - More updates add "episode-specific drift and procedural clutter".
  - It notes that SkillsBench's self-generated setting was cold-start (no verifier feedback).
  — [arXiv:2605.24117](https://arxiv.org/abs/2605.24117)
- **"From Anatomy to Smells"** (Hong, Imani, Ahmed, 1 Jul 2026): 238 real skills give a taxonomy of 13 higher-level and 44 lower-level components. From 29 literature sources the authors define "skill smells" (best-practice violations), and an automated detector finds smells in more than 99% of SKILL.md files. Smells "rarely disappear as skills evolve". — [arXiv:2607.01456](https://arxiv.org/abs/2607.01456)
- **Downstream utility study** (Cheng et al., 6 Oct 2026) on 87 SkillsBench tasks with a 37,596-skill corpus: the same skills helped some configurations and hurt others on 36.78% of tasks. Reranking by support for required operations raised first-choice pass rates by 4.35–5.80 pp. Dependency-aware (DAG) organisation helps most when 5–6 skills are supplied. The authors derive 17 authoring practices. — [arXiv:2610.08875](https://arxiv.org/abs/2610.08875)
- Related 2026 studies on how skills are written and maintained, and reusability across 138K SKILL.md files, appeared in search results but were not read. — [arXiv:2607.00911](https://arxiv.org/abs/2607.00911); [arXiv:2608.08453](https://arxiv.org/abs/2608.08453); [arXiv:2608.23067](https://arxiv.org/abs/2608.23067)

### Inferences
- The research systems that worked (Voyager, SkillWeaver) verify skills by executing them in the environment. The 2026 null or negative results come from settings without grounded feedback. That backs Brain's (and skill-creator's) choice to gate changes on replayed or with/without-skill tests, and suggests that a sampled LLM judge alone (Brain's personal path) is the weakest link.
- "Skill rot" in the literature appears as smells that persist (2607.01456), drift and clutter from repeated updates (2605.24117), and configuration-dependent harm (2610.08875). Brain's single-change rule and 10-skill cap, and Claude Code's MEMORY.md size limits and `/doctor prompt-audit`, are product responses to these.

### Gaps
- Voyager, Reflexion, ExpeL and AWM figures come from their arXiv abstracts as known; those pages were not re-fetched in this session.
- The most common smell types in 2607.01456 were not on the abstract page.
- Effect sizes for SkillEvolBench need the PDF.
- No independent replication of Perplexity's SkillLearnBench result was found.

## Known risks (memory/skill poisoning, privacy, wrong generalisation, bloat) and documented mitigations

### Takeaway
Persistent memory and skills turn a one-off prompt injection into a lasting compromise. This has been shown on ChatGPT memory (SpAIware, 2024), with query-only memory injection (MINJA), and through malicious skills in public registries. Documented mitigations are trust/audit of sources, sanitising inputs, isolating the learner from the internet, human review, versioning/rollback/redaction, read-only shared stores, size caps, expiry, and sensitive-data exclusion.

### Cited Findings
- **SpAIware (Rehberger, Sept 2024):** prompt injection from a website or document planted instructions in ChatGPT long-term memory. The macOS app then kept exfiltrating all future chats. OpenAI closed the exfiltration channel in ChatGPT 1.2024.247, but untrusted content could still write arbitrary memories. Rehberger's advice was that users review stored memories regularly. — [The Hacker News, Sept 2024](https://thehackernews.com/2024/09/chatgpt-macos-flaw-couldve-enabled-long.html); [Schneier on Security, Oct 2024](https://www.schneier.com/blog/archives/2024/10/hacking-chatgpt-by-planting-false-memories-into-its-data.html) (secondary reporting; original post not read)
- **MINJA** (Dong et al., 2025; NeurIPS 2025 / ICLR 2026 listings): an attacker poisons an agent's memory bank only through normal queries. It reports 98.2% injection success and 76.8% attack success on average. A 2026 follow-up says these were largely idealised settings and re-tests under more realistic ones. — [arXiv:2503.03704](https://arxiv.org/abs/2503.03704); [arXiv:2601.05504](https://arxiv.org/abs/2601.05504)
- **Malicious skills in the wild:**
  - Of 98,380 registry skills, 157 were confirmed malicious, with 632 vulnerabilities ("data thieves" and "agent hijackers"); 93.6% were removed within 30 days of disclosure.
  - Skills bundling scripts are 2.12x more likely to be vulnerable than instruction-only ones (31,132 skills analysed).
  - A counter-study on 238,180 skills says scanners overstate the problem: with repository context only 0.52% are non-benign.
  - A technical report found 76 malicious payloads in 3,984 skills, with some still live on clawhub.ai.
  — [arXiv:2602.06547](https://arxiv.org/abs/2602.06547); [arXiv:2601.10338](https://arxiv.org/html/2601.10338); [arXiv:2603.16572](https://arxiv.org/html/2603.16572v1); [arXiv:2605.28588](https://arxiv.org/html/2605.28588)
- **Anthropic mitigations (skills):** trusted sources only; audit every bundled file; external-URL fetching is risky because fetched content can carry instructions; `disable-model-invocation` for side-effect skills; a "Principle of Lack of Surprise" in skill-creator. — [Agent Skills overview](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/overview); [Claude Code skills](https://code.claude.com/docs/en/skills); [skill-creator](https://github.com/anthropics/skills/blob/main/skills/skill-creator/SKILL.md)
- **Anthropic mitigations (memory):**
  - API memory tool: path-traversal validation, sensitive-data stripping, size caps, expiry of unused files.
  - Managed Agents: immutable versions with actor, rollback, redaction, read-only mounts, and no credentials in memory.
  - Claude Code: memory and CLAUDE.md are context only, and enforcement belongs in hooks.
  - claude.ai: sensitive topics opt-in and certain categories never saved.
  — [Memory tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/memory-tool); [managed-agents-memory](https://github.com/anthropics/skills/blob/main/skills/claude-api/shared/managed-agents-memory.md); [Claude Code memory](https://code.claude.com/docs/en/memory); [Claude Help](https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context)
- **Perplexity mitigations:** sanitised evidence for built-in skills; no internet or connector access for the personal improvement agent; 2-occurrence creation threshold; single-change updates; abstention; 10-skill cap; held-out tests the improver cannot see; engineer approval for shared skills. — [Perplexity](https://www.perplexity.ai/en-GB/hub/blog/self-improving-skills)
- **Wrong generalisation and overfitting:** skill-creator selects descriptions by held-out test score and warns against "overfitty" changes. SkillEvolBench finds episode-specific drift. SkillsBench finds 16–18 of 84 tasks regress even with curated skills. — [skill-creator](https://github.com/anthropics/skills/blob/main/skills/skill-creator/SKILL.md); [arXiv:2605.24117](https://arxiv.org/abs/2605.24117); [arXiv:2602.12670](https://arxiv.org/abs/2602.12670)
- **Privacy:** ChatGPT, claude.ai and Gemini all separate deleting a chat from deleting the memory made from it, so users must delete both. OpenAI keeps deleted saved-memory logs up to 30 days. A critic of Brain notes that Perplexity's servers hold the context graph and all session history. — [OpenAI Memory FAQ](https://help.openai.com/en/articles/8590148-memory-faq); [Claude Help](https://support.claude.com/en/articles/11817273-use-claude-s-chat-search-and-memory-to-build-on-previous-context); [Google Help](https://support.google.com/gemini/answer/16598469?hl=en-GB); [Decrypt](https://decrypt.co/371584/perplexity-ai-agent-brain)

### Inferences
- The main risk in Brain-style personal skills is that the learning input is the user's own sessions, which contain fetched web pages and documents (the SpAIware/MINJA vector). Brain cutting the improver off from the internet helps, but the sessions it reads can still carry injected text. The post names no injection filter.
- A design aimed at the least risk would combine, in order of documented provenance:
  - Anthropic's versioned, redactable, read-only-shared memory stores.
  - Skill-creator's baseline-vs-skill eval with held-out selection.
  - Brain's paired-replay rule (new passes, old fails, controls unchanged).
  - Human approval before activation.
  - Plain, user-visible files with an off switch.
- Skill bloat is handled in three documented ways: hard caps (Brain: 10 per user), context-budget limits (Claude Code: 200 lines / 25KB index; 1,536-character descriptions; progressive disclosure) and audits (`/doctor prompt-audit`). The 2026 smell and drift papers suggest caps alone do not stop quality decay.

### Gaps
- No documented product defence was found that specifically scans session content for injected instructions before it becomes memory or skill evidence (beyond sanitising credentials/secrets).
- No published incident of Perplexity Brain or Claude skill poisoning was found.
- The full text of the 2601.05504 memory-poisoning defence paper was not read.
