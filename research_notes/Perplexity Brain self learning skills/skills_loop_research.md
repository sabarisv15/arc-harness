# Perplexity Brain / Computer: self-improving agent skills (published 2026-11-18): method, safeguards, results, benchmark, criticism

Research date: 2026-11-26. Primary source: Perplexity Engineering, "Self-improving skills", perplexity.ai/hub, dated November 18, 2026. The page lists "Perplexity Engineering" as author. Its BibTeX credits Nicholas Bien, Se Won Jang, Kate Jung, Nikila Venkat, Jarrod Bryan, Claire Beamer and Jeremy Yang — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills). The post links to no paper, PDF or arXiv preprint — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills). Unless marked otherwise, every number below is reported by Perplexity and has not been independently verified.

## The end-to-end loop (inputs, pattern detection, thresholds, skill format, scoping)

### Takeaway
One four-stage engine (Evidence → Reflection → Verification → Activation) drives two loops:
- A **daily personal loop**, per user. A new skill needs 2 independent occurrences of a behavior; an update to an existing skill needs 1 grounded occurrence. Each skill gets at most one change per run, and each user is capped at 10 auto-created skills.
- A **weekly built-in loop**. It uses sanitized cross-user data, failures that recur across sessions, and paired replay.

Skills use Perplexity's existing directory format: `SKILL.md` with name/description frontmatter, plus scripts/, references/ and assets/ folders.

### Cited Findings
**Shared engine**
- The four stages are Evidence (find past sessions where a skill was used, especially ones that fell short), Reflection (a background improvement agent reads full trajectories, not outcomes or summaries), Verification (checks that the proposal is well-formed and likely to help) and Activation (apply the change so future sessions use the new version) — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Instrumentation, quoted: "When the agent loads a skill, the harness records a skill-load event that links the skill to the session." — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Diagnostics, quoted: "When the agent sees user frustration, broken behavior, or clear inefficiency, the agent files a short, structured diagnostic". The harness then attaches the skills that were in use to that diagnostic — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- The improvement agent can abstain when the evidence does not support an edit — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Infrastructure:
  - Trajectories are stored in a provider-agnostic form.
  - Internal CLI tools decode trajectories, list which skills were loaded, and recover pre-compaction history.
  - Improvement agents run on the same harness as Computer, in sandboxes, on a background worker fleet.
  - [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)

**Personal skill loop (daily)**
- Inputs: a daily generation run preloads recent sessions, skill usage data and the catalog of existing skills. Other history is retrieved on demand. The agent has no internet or connector access — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Evidence threshold, quoted: "Creating a skill requires two independent occurrences of the same reusable behavior", while "an update to an existing skill can be justified with a single grounded occurrence" — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Each skill gets at most one change per run — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- The agent writes a **proposal**, not a direct edit. The proposal records the changes, the reasoning and the evidence — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Cap and curation:
  - Each user can have at most 10 automatically created skills.
  - At the cap, the agent can still update or remove skills. Adding a new one requires retiring an existing skill and justifying why the new one is more useful.
  - Quoted: the system "keeps only the most valuable skills, retiring skills that aren't necessary to keep a small, curated library".
  - Stated reason: the harness loads a skill index at session start, so a large library would crowd the context window.
  - [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Personalization changes context and instructions, not model weights — [Unite.AI](https://www.unite.ai/?p=525121); [Perplexity blog (Swedish edition)](https://www.perplexity.ai/sv/hub/blog/self-improving-skills)

**Built-in skill loop (weekly)**
- Evidence: sanitized data from training-eligible sessions, covering both failures and clean "control" sessions. Credentials, secrets, attached files and media are stripped — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Scenario generation:
  - An agent turns failures into self-contained tests.
  - Connector inputs are replaced with synthetic files.
  - A separate check confirms that the current skill actually fails on each scenario.
  - [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Weekly revision job: it "looks for skill failures that recur across multiple sessions, so a single bad session doesn't drive an edit." Each recurring failure gets its own improvement run. That run sees the root-cause descriptions and the clean sessions, but **not the held-out failure scenarios** — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)

**Skill format (from Perplexity's earlier skills design post, May 1, 2026)**
- Each skill is a directory containing a `SKILL.md` (frontmatter plus instructions). Optional folders are `scripts/`, `references/` and `assets/`, plus a `config.json` for first-run setup — [Perplexity skills design post](https://www.perplexity.ai/hub/blog/designing-refining-and-maintaining-agent-skills-at-perplexity)
- Frontmatter:
  - `SKILL.md` "must have both a name and a description", and the name must match the directory name.
  - The description is a routing trigger. It typically starts with "Load when..." and stays under about 50 words.
  - Other fields are `depends:` (hierarchical dependencies) and `metadata:` (reviews and evals).
  - [Perplexity skills design post](https://www.perplexity.ai/hub/blog/designing-refining-and-maintaining-agent-skills-at-perplexity)
- Progressive disclosure has three tiers:
  - Index: name and description, about 100 tokens per skill, injected into the system prompt at the start of the conversation.
  - Load: the full `SKILL.md` body, ideally under about 5,000 tokens.
  - Runtime: files read only when needed.
  - [Perplexity skills design post](https://www.perplexity.ai/hub/blog/designing-refining-and-maintaining-agent-skills-at-perplexity)
- Loading mechanics: `load_skill` copies the skill directory into an isolated sandbox, recursively loads its dependencies, and strips the frontmatter before the model sees the body — [Perplexity skills design post](https://www.perplexity.ai/hub/blog/designing-refining-and-maintaining-agent-skills-at-perplexity)
- The Nov 18 post itself names no file format. It describes skills as reusable instructions that can include scripts and supporting resources — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)

**Scoping**
- Today there are two scopes:
  - **Personal** skills, built from one user's memory and session history.
  - **Built-in** skills, refined from aggregate patterns across all sessions.
  - [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Project and organization skills are future work only (see the last section) — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)

### Inferences
- A re-implementation needs four pieces:
  - Skill-load event logging that links each skill to its session.
  - An in-session "diagnostic" tool that the agent itself calls on frustration, broken behavior or inefficiency, tagged with the active skills.
  - A daily batch agent that has read-only access to trajectories and the skill catalog, and no network access.
  - A proposal object (diff + reasoning + evidence references) that passes deterministic validation before it is applied.
- The 2-occurrence threshold for a new skill and the 1-occurrence threshold for an update are simple counting rules over the evidence. They are enforced by the agent's instructions and by validation, not by a learned classifier. That is my reading; the post does not say how "independent" is checked.
- Hiding the held-out failure scenarios from the revising agent works like a train/test split. It stops the agent from overfitting the skill to the exact replay test.

### Gaps
- The post does not say how "independent occurrences" are defined or checked (for example, separate sessions or separate days).
- The prompt or instructions given to the improvement agent are not published.
- The proposal schema and the exact deterministic checks are not published.
- Whether user corrections (explicit "no, do it this way" turns) are a distinct signal, or are only covered under "user frustration", is not stated.
- The model used for the improvement agent is not named.

## Safeguards (paired replay, engineer review, regressions, rollback, user visibility)

### Takeaway
Built-in skills get strong gates: paired replay where the revised skill must pass every test scenario and the original must fail at least one, control scenarios that must still pass, an LLM-judge confirmation, and engineer approval of a pull request. Personal skills get only deterministic checks plus LLM-judge audits of a sample. There is no prior user approval for personal skills; visibility is an opt-out toggle and a Plugins tab. Rollback and version history are not described.

### Cited Findings
- Paired replay for built-in skills:
  - The original and revised skills run on the same scenarios.
  - To pass, every test scenario must pass with the revised skill, and at least one must fail with the original.
  - Control scenarios must still pass, which is the regression check.
  - An LLM judge also confirms that the specific failure occurred.
  - [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Human review: candidate changes and their results go into a pull request, and they take effect only if an engineer approves. "The bar for changes is high" because built-in skills affect everyone — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Worked rejection example (room preservation):
  - The task adds furniture while preserving architecture and fixtures. In the failure, the agent moved fixed room features.
  - The revision fixed the target (paired diagnostic 0 → 1 on one scenario).
  - But one of three previously passing checks scored lower, so the average fell from 1.00 to 0.83.
  - The revision is shown as **NOT MERGED**.
  - [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Personal-skill gates:
  - Deterministic checks confirm that proposals are well-formed and applicable.
  - "An LLM judge audits sampled proposals". The sampling rate is not given.
  - [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Churn limits: at most one change per skill per run, and at most 10 auto-created skills per user — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- User control:
  - Users can turn improvement off.
  - They can see which skills Brain authored in the **Plugins tab**.
  - They can choose which skills are enabled.
  - The feature is on by default for eligible users.
  - [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- The post does not describe rollback, version history, or per-skill editing by users — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)

### Inferences
- Personal skills are effectively "apply, then let the user disable". No pre-activation user approval is described. The only guard against a bad skill for one user is validation, the sample audit, and the next daily run, which can update or remove the skill.
- The NOT MERGED example shows the regression gate is strict: any drop on a control check blocks the change.

### Gaps
- No rollback or versioning mechanism is described for either loop.
- No rate is given for how often personal proposals are rejected or abstained.
- The audit sampling rate and what happens when an audit fails are not stated.

## Results: exact numbers, definitions, design, caveats

### Takeaway
All numbers are Perplexity's own. The headline 72.9% vs 6.5% is an **adoption** metric: the share of users who got at least one new personal skill. It is not a quality metric. The quality-type signals are smaller: tool-call failures down 11% (about 7% excluding background runs), dissatisfaction down 7.6%, and SkillLearnBench up from 43.8% to 62.5% on just 16 paired instances. Sample size, assignment method and significance are not reported for the randomized test.

### Cited Findings
**Scale**
- "Over 80,000 personal skills for over 20,000 users" from Aug 1 to Nov 14, 2026 — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills); [Unite.AI](https://www.unite.ai/?p=525121)
- More than 100,000 automatic updates to over 30,000 existing personal skills. **Note the different window: Sept 4 to Nov 14**, not Aug 1 — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills); [Unite.AI](https://www.unite.ai/?p=525121)

**Domain breakdown** (a different sample: 64,230 skills created Aug 1 to Nov 4)

| Domain | Share |
|---|---|
| Software engineering | 11.0% |
| Research and briefings | 10.1% |
| Sales, CRM & ops | 9.9% |
| Finance & investing | 9.9% |
| Personal & lifestyle | 5.2% |

The ten domains shown cover 80.3% — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)

**Eight-week randomized production test**
- Quoted: "We conducted an eight-week randomized test on production traffic". The treatment group had automatic personal-skill improvement enabled; the control group had it disabled — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- "72.9% of people with skill improvement enabled got at least one new personal skill", versus 6.5% of controls who added one manually — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- 53% of the treatment group had a personal skill loaded in a conversation they started, versus 13% of controls. Their turns loaded a personal skill "about 3.6 times as often" — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- 63% of customers who got a Brain-written skill used one again in a later conversation within four weeks — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- The tool-call failure rate fell 11% across all Computer activity, and about 7% excluding background runs — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Medium/high-dissatisfaction threads per user fell 7.6% — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- There was no measurable change in cost or response time — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Not reported: test dates, number of users per arm, assignment method, confidence intervals or significance — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Perplexity's own caveat, quoted: "These early tests demonstrate promising results, and we expect the improvements to increase over time" — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)

**Offline SkillLearnBench**
- Quoted: "Computer used prior task trajectories to create one personal skill for each of nine task families". Then: "Across 16 paired evaluation instances, task success increased from 43.8% without skills to 62.5% with generated skills" — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- The nine task families are not named, and the models and harness settings are not given — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Unite.AI notes that this covered only a subset of the benchmark — [Unite.AI](https://www.unite.ai/?p=525121)

**Built-in case study**
- Edits to an ecommerce skill "led to a 6% quality increase at 32% lower cost". Quality was measured by an automated judge — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)

### Inferences
- 43.8% of 16 is 7 successes and 62.5% of 16 is 10 successes. The SkillLearnBench gain is therefore **3 more instances solved out of 16**: a small sample with no confidence interval, and plausibly within run-to-run noise.
- The 72.9% vs 6.5% gap compares automatic creation with manual creation. It mostly shows that the feature produces skills, not that the skills help. The 63% four-week reuse rate and the 11%/7.6% reductions are the closer proxies for benefit.
- The 11% tool-failure drop is measured "across all Computer activity", which includes background runs. The user-facing figure is about 7%.

### Gaps
- Arm sizes, randomization unit, dates and statistical tests for the eight-week test are not given.
- How "dissatisfaction" is classified is not given (presumably an automated classifier).
- The ecommerce judge rubric and the baseline cost are not given.

## What is SkillLearnBench

### Takeaway
SkillLearnBench is a public academic benchmark from CMU and Amazon AGI, posted to arXiv on 22 Apr 2026 under CC BY 4.0 and accepted at COLM'26. It is not Perplexity's. Perplexity ran only a subset (nine task families, 16 paired instances) with its own agent, so its numbers cannot be compared with the paper's tables.

### Cited Findings
- arXiv:2604.20087, "SkillLearnBench: Benchmarking Continual Learning Methods for Agent Skill Generation on Real-World Tasks". v1 is dated 22 Apr 2026 and is the only version. The license is CC BY 4.0 — [arXiv](https://arxiv.org/abs/2604.20087)
- Authors:
  - Carnegie Mellon University: Shanshan Zhong, Yi Lu, Jingjie Ning, Yibing Wan, Lihan Feng, Yuyi Ao, Sean Ammirati, Chenyan Xiong.
  - Amazon AGI: Leonardo F. R. Ribeiro, Markus Dreyer.
  - [Project page](https://cxcscmu.github.io/SkillLearnBench/)
- The project page says it was accepted at COLM'26, and that "Our data and code are open-source": [github.com/cxcscmu/SkillLearnBench](https://github.com/cxcscmu/SkillLearnBench) — [Project page](https://cxcscmu.github.io/SkillLearnBench/)
- Tasks:
  - 20 verified, skill-dependent tasks across 15 sub-domains in 6 categories: Software Engineering, Information Retrieval, Productivity Tools, Data & Analytics, Content & Creative, and Utilities & Other.
  - 17 tasks are adapted from SkillsBench and 3 are new. Examples are python-scala-translation, travel-planning and earthquake-plate-calculation.
  - [arXiv HTML](https://arxiv.org/html/2604.20087v1)
- Instances: each task has 2–6 instances, 100 in total. One seed instance is used to generate the skill, which is then tested on all instances — [arXiv HTML](https://arxiv.org/html/2604.20087v1)
- Three-level evaluation — [Project page](https://cxcscmu.github.io/SkillLearnBench/)
  - Skill quality: coverage, executability, safety.
  - Trajectory: alignment, skill usage rate.
  - Task outcome: accuracy from deterministic verifiers, and token-based efficiency.
- Setup:
  - Methods: One-Shot, Self Feedback (K=2), Teacher Feedback (K=3) and Skill Creator, with No Skill and Human-authored as references.
  - Generator LLMs: Claude Haiku 4.5, Sonnet 4.6, Opus 4.6, Gemini 3.1 Flash Lite, Gemini 3 Flash and Gemini 3.1 Pro.
  - The solving agent is Claude Sonnet 4.6 at temperature 0, with up to 100 turns in a containerized sandbox. The judge is GPT-5-mini.
  - [arXiv HTML](https://arxiv.org/html/2604.20087v1)
- Paper headline accuracies (average task accuracy, %) — [arXiv HTML](https://arxiv.org/html/2604.20087v1)

| Condition | Accuracy |
|---|---|
| No Skill | 10.17 |
| One-Shot | 30.44 |
| Self Feedback | 31.08 |
| Teacher Feedback | 27.47 |
| Skill Creator | 27.33 |
| Human-authored | 74.50 |

- Findings — [arXiv](https://arxiv.org/abs/2604.20087); [Project page](https://cxcscmu.github.io/SkillLearnBench/)
  - All methods beat the no-skill baseline, but none wins on every task and LLM.
  - Stronger LLMs don't reliably help.
  - Methods work better on tasks with clear, reusable workflows.
  - External feedback helps over several iterations, while "self-feedback alone induces recursive drift".
- In the paper, skills are "structured Markdown documents that specify when to apply them, the steps to follow, and the required knowledge" — [arXiv HTML](https://arxiv.org/html/2604.20087v1)

### Inferences
- Perplexity's 43.8% no-skill baseline is far above the paper's 10.17% average. This suggests either an easier subset or a stronger agent and harness. Either way, Perplexity's relative gain cannot be placed on the paper's leaderboard.
- The paper's "recursive drift" finding fits Perplexity's design choices: external evidence (real trajectories, diagnostics, paired replay) rather than self-critique only, one change per run, and the ability to abstain. Perplexity does not draw this link itself.

### Gaps
- Which 9 of the 20 tasks Perplexity used is unknown, and so is whether "16 paired instances" excludes the seed instances.
- There is no sign that Perplexity submitted to the public SkillLearnBench leaderboard. I did not check the leaderboard page in detail.

## Future plans

### Takeaway
Perplexity plans to extend improvement to user-authored skills, skills shared within projects, and organization skills. Availability today is US Max subscribers only, on by default.

### Cited Findings
- Planned expansion: user-authored skills, project-shared skills and organization skills — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Unite.AI calls how this mix will work for team workflows an "open product question" — [Unite.AI](https://www.unite.ai/?p=525121)
- Availability: all US Max subscribers, on by default for eligible users, and can be turned off — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Context: Brain itself is a self-improving memory system that builds a context graph and reviews it periodically, for example overnight. It launched earlier as a research preview for Max and Enterprise Max. Earlier company figures were about +25% answer correctness on previously seen tasks and about 13% lower cost — [Quantum Zeitgeist](https://quantumzeitgeist.com/perplexity-brain-teach-agents-work/); [Perplexity Brain memory post](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)

### Inferences
- Moving to project and org scopes would need the built-in-style gates (sanitization, cross-user recurrence, review), because one bad edit would affect several people. This is my reasoning, not stated by Perplexity.

### Gaps
- No timeline is given for the project and org scopes.

## Independent analysis and criticism

### Takeaway
I found no independent replication or rigorous third-party critique of the skills numbers. The coverage I could read (Unite.AI) mostly repeats Perplexity's claims and flags only that the numbers are company-reported, the benchmark is a narrow subset, and team-scope is open. Decrypt, Futurum and FourWeekMBA could not be read: Decrypt and FourWeekMBA returned 403, and no Futurum article on the skills launch was found.

### Cited Findings
- Unite.AI (Nov 18, 2026) is credited to "Aiden Cross", which the site describes as an AI-generated research agent, with review by the editorial team. It relays the company figures and notes that the benchmark covered only a subset. It "does not verify the production or benchmark results" — [Unite.AI](https://www.unite.ai/?p=525121)
- Decrypt: its article on Brain learning from mistakes was found but returned 403. Search snippets say Decrypt noted that earlier Brain metrics were internal numbers, not third-party benchmarks, and that Brain makes Computer better at tasks it has already done rather than making the models smarter. These points come from snippets only and are unverified — [Decrypt](https://decrypt.co/371584/perplexity-ai-agent-brain)
- FourWeekMBA's headline is "Perplexity Brain Writes Skills for 72.9% of Users vs 6.5%". The body could not be fetched (403) — [FourWeekMBA](https://fourweekmba.com/ai-perplexity-brain-writes-skills-for-72-9-of-users-vs-6-5/)
- A DEV Community post on the earlier Brain memory launch raises a concern that the feedback loop could favor short-term gains over long-term understanding. This comes from a search snippet only and concerns Brain memory, not skills specifically — [DEV Community](https://dev.to/obliq/perplexity-launches-brain-a-self-improving-memory-system-that-builds-a-context-graph-of-an-agents-50ec)
- Quantum Zeitgeist's piece covers the earlier Brain memory launch (+25% correctness, -13% cost), not the Nov 18 skills post — [Quantum Zeitgeist](https://quantumzeitgeist.com/perplexity-brain-teach-agents-work/)
- Perplexity's own posts on X, Nov 2026: "Brain learns how you work from past sessions and memory, then writes and updates personalized skills for future tasks" — [Perplexity on X](https://x.com/perplexity_ai/status/2123449395882701224). Aravind Srinivas's post describes the improvement agent reading full session trajectories; the full thread could not be fetched (402), and the text comes from a search snippet — [Aravind Srinivas on X](https://x.com/AravSrinivas/status/2123451045657690627)

### Inferences
These are my own critiques, not sourced:
- The headline metric (72.9% vs 6.5%) is close to tautological: turning on automatic creation raises creation.
- Benefit metrics are modest: tool-call failures down 7–11%, dissatisfaction down 7.6%.
- Arm sizes and significance are not given.
- The offline gain is 3 of 16 instances.
- The ecommerce result uses an automated judge.
- The scale figures mix windows: Aug 1–Nov 14 for creations, Sept 4–Nov 14 for updates, Aug 1–Nov 4 for the 64,230-skill domain breakdown.

### Gaps
- No Futurum Group analysis of the skills launch was found.
- The bodies of the Decrypt and FourWeekMBA articles could not be read.
- No academic or independent replication exists as of 2026-11-26.
