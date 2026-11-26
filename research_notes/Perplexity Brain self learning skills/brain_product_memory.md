# Perplexity Brain as a product: personalization and memory in Perplexity Computer (as of 2026-11-26)

Scope: what Brain is and how it works for the user. The research details of self-improving skills (four-stage loop, SkillLearnBench, built-in skill replay) are covered by another researcher; this file includes only how skills fit the product.

Background, for context: Perplexity Computer (the agent product) launched about 2026-02-25, Max-only at $200/month at first, with Pro and Enterprise "in the coming weeks" — [VentureBeat, 2026-02-26](https://venturebeat.com/ai/perplexity-launches-computer-ai-agent-that-coordinates-19-models-priced-at).

## 1. Announcement and launch dates; what each announcement added

### Takeaway
There were two launches. On 2026-06-18 Brain arrived as a "self-improving memory system": a context graph plus an LLM wiki about the user's work, in Research Preview for Max and Enterprise Max. On 2026-11-18 Brain gained automatic writing and updating of personal agent skills, on by default for US Max subscribers. Sources disagree on whether the November feature also reached other plans.

### Cited Findings
- **2026-06-18, initial launch.** Perplexity's blog "Self-improving memory for agents" says Brain "builds a context graph of the work Computer performs", reviews it at set intervals (for example overnight), and uses that review to improve future work. It is rolling out in Research Preview to Max and Enterprise Max subscribers. The post adds "We will announce new capabilities soon." — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)
- Perplexity's X launch post: "Introducing Brain in Computer. Brain is a continuously learning memory system. Every task on Computer plugs into a context graph built by Brain. It makes Computer more stateful with every run. Available as a research preview for all Perplexity Max subscribers." (from the search snippet; the page itself returned HTTP 402) — [Perplexity on X](https://x.com/perplexity_ai/status/2067642139014742348)
- Press dated the launch Thursday 2026-06-18 — [Crypto Briefing](https://cryptobriefing.com/perplexity-brain-memory-system-computer/); [MemX blog](https://memx.app/blog/perplexity-brain-agent-memory-vs-you/) (also says 2026-06-18)
- How the June launch was framed: traditional AI memory centers on user preferences, working styles and contacts. Brain instead focuses on what the agent did: what worked, what failed, and what corrections were made — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)
- **2026-11-18, skills update.** The blog "Self-improving skills" says "We're extending Brain to automatically create and update agent skills." Personal skills are built from a user's memory and session history. Built-in skills are refined from patterns across many sessions — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Perplexity's X post: "Computer's personalized self-improvement agent, Brain, now automatically creates self-improving agent skills for you. Brain learns how you work from past sessions and memory, then writes and updates personalized skills for future tasks." (search snippet) — [Perplexity on X](https://x.com/perplexity_ai/status/2123449395882701224)
- Aravind Srinivas: "Brain, which already maintains a knowledge wiki about your work, now also writes and updates agent skills for you based on your past sessions. An improvement agent reads the full session trajectories…" (search snippet) — [Aravind Srinivas on X](https://x.com/AravSrinivas/status/2123451045657690627)
- The skills update was already running before the announcement: more than 80,000 personal skills were written for more than 20,000 users between 2026-08-01 and 2026-11-14 — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-skills)
- An independent review lists "Brain" among Computer's November 2026 changes — [Karo Zieminski, Product with Attitude, 2026-11-12](https://karozieminski.substack.com/p/perplexity-computer-review)

### Inferences
- Because skills had been generated since 2026-08-01, the November announcement made public a feature that was already live for test groups (the randomized test ran eight weeks). It was not a same-day launch.
- The product story moved from "Brain remembers your work context" in June to "Brain also turns your repeated work into procedures" in November.

### Gaps
- I found no help-center changelog entry dated for either launch, and no exact time for the November post.
- I could not fetch the X posts directly (HTTP 402), so their quotes come from search snippets.

## 2. The "knowledge wiki": what it stores, how it is built and updated, how the user sees and edits it

### Takeaway
Brain keeps an LLM-written wiki and graph of the user's work: Concepts, Entities and Workstreams that link projects, people, documents, decisions and open loops. Every entry carries a link to the session, file or connector data it came from. It is rebuilt in the background (overnight or periodically) from four inputs: sessions, connected tools, files and artifacts created in Computer, and user corrections. The user browses and edits it at perplexity.ai/computer/memory.

### Cited Findings
- What it is: "a self-improving memory system that builds a working model of your projects, people, and files so Perplexity Computer has the context it needs for long-running work." — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- Structure: entries are organized into **Concepts, Entities, and Workstreams**, which the user can browse as a **wiki and a graph**. Entries connect projects, people, documents, decisions and open loops — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- Provenance: each entry links back to the session, file or source behind it — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain); [Perplexity blog, June](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)
- Build inputs (Help Center): Brain runs in the background and learns from "your sessions, connected tools, files and artifacts you create in Computer, and your corrections." It uses only the user's own activity and ignores incognito sessions — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- Build inputs (June blog): the context layer is an LLM wiki, updated incrementally overnight from sessions, connector results, changes in source documents, and corrections. It forms a "traceable graph" of ideas, people and projects linked to past work — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)
- Brain also learns which projects, connectors, artifacts and sources lead to good outputs, and records user corrections and dead-end sources — [Perplexity blog](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)
- Update semantics: each run "confirms what is still true, updates what has changed, and marks stale information." — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- Viewing and editing: the Memory page (perplexity.ai/computer/memory) shows entries and their connections and opens the original source. The user can edit or delete any entry, and "corrections carry into Brain's next run." — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- Memory and Brain are different things. Memory stores preferences and shared details to personalize answers. Brain organizes working context so Computer can move work forward, and over time it helps build a richer Memory. Search never accesses Brain, which exists only in Computer sessions — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain); [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)
- **Project Brain**: a shared Brain is kept automatically from a project's sessions and files, and everyone in the project sees the same one. Contributors can edit it, viewers can read it, and the project owner controls the memory toggle. The owner's "Use session creator's memory" toggle decides whether sessions also draw on each starter's personal memory; with it off, sessions use only the shared Brain — [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)
- Deleting a Project Brain entry: Project settings > Sources > Brain > select the entry > Delete > Confirm delete (from the search-result summary of Help Center pages, not seen on a fetched page) — [Help Center search result](https://www.perplexity.ai/help-center/en/articles/10352961-what-are-projects)
- Brain "doesn't take actions or message you." — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- The November skills post describes the wiki as linking facts about the user to supporting evidence. Skills hold procedures for recurring tasks and sit alongside the wiki rather than replacing it — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)

### Inferences
- The design splits **declarative knowledge** (the wiki: facts, entities, workstreams, each with provenance) from **procedural knowledge** (skills). Both are written offline by a background agent, not during the chat.
- Changes are batched (overnight or each run), so a correction usually takes effect on the next run, not immediately. MemX makes the same point about latency (see section 7).

### Gaps
- I found no description of the wiki's storage format (markdown pages or a database), size limits, or how conflicts between entries are resolved.
- No source gives the exact schedule. The June blog says "overnight" or "set intervals"; the Help Center says only "in the background".

## 3. How memory and skills are used at run time in Computer

### Takeaway
The wiki is "automatically loaded onto the agent sandbox" for every Computer task, so the agent can read it as working context. Skills follow progressive disclosure: the harness makes available skills discoverable, then loads a skill's full instructions into context only when the agent asks for it. Users can also name a skill in a prompt.

### Cited Findings
- "The context layer is an LLM wiki … automatically loaded onto the agent sandbox." Every task on Computer plugs into the context graph — [Perplexity blog, June](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents); [Perplexity on X](https://x.com/perplexity_ai/status/2067642139014742348)
- At run time Brain supplies a refreshed picture of what the user is likely trying to do, based on past sessions and on what has and hasn't worked. The claimed benefits are faster answers, more reliable source selection, and less wasted time and tokens — [Perplexity blog, June](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)
- Skills: "The harness makes available skills discoverable and loads their instructions into context when the agent requests them." Users can also call a skill by name in a prompt — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)
- The harness logs skill-load events against sessions, and the agent files diagnostics when it detects frustration, broken behavior or inefficiency — [Futurum, 2026-11-20 (AI-written, not editor-reviewed)](https://futurumgroup.com/insights/perplexitys-brain-learns-on-the-job-self-improving-agent-skills/)
- Personalization "changes context and instructions, not model weights." — [Futurum](https://futurumgroup.com/insights/perplexitys-brain-learns-on-the-job-self-improving-agent-skills/); [The Agent Log](https://theagentlog.com/updates/2026-11-18-perplexity-brain-self-improving-skills/)
- A daily background run reviews recent sessions and skill-usage data, then decides whether to create a skill, update one, or change nothing. Each user is capped at 10 automatically created skills; at the cap, a new skill means retiring an old one — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)
- In the randomized test, skill loading in user-started conversations rose from 13% to 53% — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)
- General Search Memory (not Brain) is used "only when they would help the answer", and any memory source that shapes an answer is cited — [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)

### Inferences
- "Loaded onto the sandbox" suggests the wiki lives as files in the agent's workspace that the agent reads or searches as needed, rather than being pasted whole into the prompt. Perplexity does not say this explicitly.
- Skill loading matches the Agent Skills pattern Anthropic documents (metadata always visible, body loaded on request), but Perplexity does not name a standard.

### Gaps
- I found no public detail on wiki retrieval: whether it uses embeddings or search, how much enters context, or whether wiki use is cited in answers the way Search Memory is.
- Nothing says whether Brain context is used in background or scheduled runs, or for Teammates.

## 4. User controls and privacy

### Takeaway
Brain has its own toggle (Settings → Memory settings → Brain) and a separate Skill-improvement toggle. Users can view, edit and delete wiki entries. Brain-authored skills appear under Plugins and can be disabled. Turning Brain off stops new writes but, as far as documented, does not erase what is already stored. Admins can disable Brain for an organization, Enterprise data is never used for training, incognito sessions are ignored, and AI-based filtering tries to keep credentials out of memory.

### Cited Findings
- Toggle: Settings → Memory settings → Brain, separate from Search History in Memory. Turning it off "stops Brain from writing new knowledge" from the user's activity. The page does not say that existing entries are deleted — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- For the general Memory toggle, Perplexity says turning it off "doesn't clear existing memories"; they must be cleared in Manage memories — [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)
- Edit and delete: the user can edit or delete any Brain entry at perplexity.ai/computer/memory — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- Skill controls: Skill improvement is on by default for eligible users. Brain can create and update only skills it created. Those skills appear under **Plugins → Installed → Skills** with Brain as author. Turning off Skill improvement stops new changes but keeps existing skills, and turning off Brain also turns off Skill improvement — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- The Plugins tab shows available skills, marks the ones Brain wrote, and lets the user choose which are enabled. Personal skill improvement "can be turned off." — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Safeguards on automatic skill changes: personal updates pass automated checks plus sampled model audits, not human approval of each change. New automatic skills need two independent examples; existing skills can change after one grounded example. Shared built-in skills need engineer approval and use sanitized evidence from training-eligible sessions — [The Agent Log](https://theagentlog.com/updates/2026-11-18-perplexity-brain-self-improving-skills/); [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Incognito: Brain ignores incognito sessions. Memory and search history are always off in incognito, and incognito questions are never kept or used for memory — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain); [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)
- Sensitive data: Brain uses AI-based sensitive-information filtering, similar to Search Memory, "to reduce the chance" that credentials or passwords are saved. For Search Memory, Perplexity says keeping out health and financial details is not guaranteed — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain); [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)
- Training use: Brain is built only from the user's own activity and used only to improve that user's answers. The **AI Data Retention** setting covers searches used to improve models, not what Brain writes. Enterprise data is never used for training — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- For Search Memory, Perplexity "may use memory content to improve models for everyone"; the opt-out is AI Data Retention under Settings → Preferences → Artificial Intelligence — [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)
- AI Data Retention is on by default for Free, Pro and Max — [Karo Zieminski review, 2026-11-12](https://karozieminski.substack.com/p/perplexity-computer-review)
- Retention after deletion: cleared memories "may be logged for up to 30 days" for safety, debugging and to prevent immediate re-creation. This is stated for Memory in general; the page does not say it covers Brain specifically — [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)
- Enterprise and admin: org admins can disable Brain for members at Organization settings → Memory → Enable Brain. In Enterprise Pro, memories belong to the organization, and Brain follows the org's Memory setting by default. Enterprise admins can turn off memory-access features org-wide — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain); [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)

### Inferences
- The Help Center sentence that AI Data Retention "covers searches … not what Brain writes" can be read two ways: Brain content is not used for training, or Brain content is outside that toggle's reach. The other sentence ("used only to improve your own answers") points to the first reading. The second sentence of the built-in-skills process says shared skills use "training-eligible sessions", so a user's sessions (not their wiki) can feed shared skill improvements unless retention is off. This is my reading and is not confirmed.
- Deleting is a separate step from turning Brain off, as with Memory.

### Gaps
- No Brain-specific retention period after deletion, and no export or download feature, is documented.
- Nothing says whether Brain-authored skills can be hand-edited (as opposed to enabled or disabled) or deleted from Plugins.
- No data-residency or regional storage details were found.

## 5. Availability and pricing

### Takeaway
Brain (wiki and memory) is in Research Preview for Max ($200/month, or $2,000/year) and Enterprise Max subscribers using Computer. Automatic personal skill improvement is documented as US Max only and on by default, though one Perplexity social post says it reaches all US consumer and enterprise subscribers. Enterprise Max per-seat pricing is not confirmed from a primary page.

### Cited Findings
- Brain: "Research Preview for Max and Enterprise Max subscribers using Computer." — [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain); [Perplexity blog, June](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)
- Skill improvement: "available to all US Max subscribers and is on by default" — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills); [Help Center: What is Brain?](https://www.perplexity.ai/help-center/en/articles/19700001-what-is-brain)
- **Conflict:** an official Perplexity social post (Threads per The Agent Log; X per search snippets) says personal skill improvement is available to all **consumer and enterprise subscribers in the US**. The Agent Log has not checked entitlement on each plan — [The Agent Log](https://theagentlog.com/updates/2026-11-18-perplexity-brain-self-improving-skills/)
- Max: $200/month or $2,000/year, with 10,000 credits a month that do not roll over and a one-time 35,000-credit bonus for new subscribers. Extra credits cost $1 per 100 — [Karo Zieminski review, 2026-11-12](https://karozieminski.substack.com/p/perplexity-computer-review). Perplexity's pricing page shows Max at $167/month billed annually (about $2,000/year), with 10,000 monthly credits and 35,000 bonus credits — [Perplexity pricing](https://perplexity.ai/hub/pricing?p=enterprise)
- Pro: $20/month ($17/month billed annually) with weekly Computer usage. Pro is not listed for Brain — [Karo Zieminski review](https://karozieminski.substack.com/p/perplexity-computer-review); [Perplexity pricing](https://perplexity.ai/hub/pricing?p=enterprise)
- The pricing comparison table has a "Brain" row, but its values could not be read reliably — [Perplexity pricing](https://perplexity.ai/hub/pricing?p=enterprise)
- Enterprise Max (unverified): launched in 2025 at $325/user/month per Perplexity's launch post (as reported in search results). A secondary capture lists $271/seat/month billed annually with 15,000 monthly Computer credits per seat. I could not confirm either figure on a fetched primary page — [Perplexity Enterprise blog](https://hub-prod.perplexity.ai/hub/blog/power-your-organization-s-full-potential); [TestingCatalog](https://www.testingcatalog.com/perplexity-launches-enterprise-max-for-organizations)
- Regions: the only regional restriction documented is "US" for skill improvement. No regional limit is documented for Brain memory itself — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)

### Inferences
- The wiki and memory remain "Research Preview" as of November 2026. No source says it has reached general availability.

### Gaps
- No confirmed current Enterprise Max per-seat price from a primary page.
- No statement on availability outside the US for Brain memory, and no evidence of any rollout outside the US for skills.

## 6. Reported results and how they were measured

### Takeaway
All figures are Perplexity's own. For memory (June): +25% answer correctness on tasks Computer has seen before, +16% recall, and 13% lower cost on tasks that need historical context. No method, sample size or baseline was published. For skills (November) there was a randomized eight-week test with product metrics; that method is the other researcher's scope and only headlines are given here. No independent verification exists.

### Cited Findings
- Memory: "early measurements" show a 25% increase in answer correctness on tasks Computer has seen before, a 16% increase in recall, and 13% lower cost for tasks that need historical context. Users who use Brain longer see larger gains. FIG. 01 charts Correctness, Recall and Efficiency, but **no evaluation method, sample size or baseline is described** — [Perplexity blog, June](https://www.perplexity.ai/hub/blog/self-improving-memory-for-agents)
- Press repeated these figures as company-cited without checking them — [Crypto Briefing](https://cryptobriefing.com/perplexity-brain-memory-system-computer/)
- MemX notes there is no independent benchmark yet, citing MarkTechPost — [MemX blog, 2026-06-29](https://memx.app/blog/perplexity-brain-agent-memory-vs-you/)
- Skills headlines (randomized eight-week test): 72.9% of users with improvement on got at least one new skill, against 6.5% of controls. Skill loading rose from 13% to 53%. Tool-call failures fell 11% across all Computer activity (about 7% excluding background runs). Medium or high dissatisfaction threads per user fell 7.6%. Cost and latency showed no measurable change — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)
- 63% of customers who got a Brain-written skill used one again in a later conversation within four weeks (from a search summary of Unite.ai; not seen on a fetched page) — [Unite.ai](https://www.unite.ai/perplexity-brain-creates-and-updates-agent-skills-from-experience/)

### Inferences
- "Tasks Computer has seen before" suggests a repeated-task evaluation, with and without Brain context. That is a favourable setting for memory, and the figure says nothing about new tasks.

### Gaps
- No method, dataset, judge or baseline has been published for the 25%, 16% or 13% figures. No third-party reproduction was found.

## 7. Criticism, limitations, privacy concerns, independent reviews

### Takeaway
There is no independent hands-on test of Brain. Criticism comes from commentators: the vendor holds the memory and it cannot be moved elsewhere, the graph of a user's reachable tools is a larger attack surface, gains arrive the next day rather than immediately, all metrics are vendor-reported, and enterprises may want finer retention controls. Perplexity itself lists limits: learned skills can be wrong, there is a cap of 10 auto-skills, no human approval of each personal change, and user-written or org skills are not covered yet.

### Cited Findings
- MemX: memory is "the vendor's asset", with no portability to ChatGPT, Claude or Gemini, so it locks users in. The persistent graph creates "a durable map of what it can reach across your tools". Improvements apply the next day, and the figures are unverified. **Caveat:** the author is a founding engineer at MemX, which sells a competing portable memory app — [MemX blog, 2026-06-29](https://memx.app/blog/perplexity-brain-agent-memory-vs-you/)
- Ownership: one review says Perplexity's infrastructure holds the context graph, the wiki and all session history, giving users "transparency … but not ownership" (from a search summary) — [explainx.ai](https://explainx.ai/blog/perplexity-brain-computer-memory-system-2026)
- Enterprises are likely to want more granular controls over what Brain keeps, especially sensitive project data (from a search summary) — [explainx.ai](https://explainx.ai/blog/perplexity-brain-computer-memory-system-2026)
- The Agent Log: learned instructions can still be wrong; personal updates get automated checks and sampled audits, not human approval of each change; the reliability gains come from Perplexity's own tests; The Agent Log did not test the feature — [The Agent Log](https://theagentlog.com/updates/2026-11-18-perplexity-brain-self-improving-skills/)
- Futurum names skill drift and memory contradiction as general risks for agentic systems. Its open questions: will users adopt Brain-written skills, will built-in skill changes measurably raise reliability, and will the system pass compliance in regulated industries. **Caveat:** the article was written by an LLM and not reviewed by editors — [Futurum, 2026-11-20](https://futurumgroup.com/insights/perplexitys-brain-learns-on-the-job-self-improving-agent-skills/)
- Context from the wider Computer product: an independent nine-month review scores cost predictability 5/10, cites user reports of runaway runs burning 3,000–15,000 credits, and lists prompt injection as a risk (Zenity Labs showed a zero-click attack on Comet's agent). It has no hands-on Brain test — [Karo Zieminski review, 2026-11-12](https://karozieminski.substack.com/p/perplexity-computer-review)
- Perplexity's own limits: a cap of 10 auto-created skills per user; improvement of user-written, project and organization skills is future work — [Perplexity blog, November](https://www.perplexity.ai/hub/blog/self-improving-skills)
- Perplexity's own caveat on Search Memory: avoiding sensitive health or financial data "isn't guaranteed" — [Help Center: Memory](https://www.perplexity.ai/help-center/en/articles/10968016-memory)

### Inferences
- The main privacy point for users: turning Brain off does not appear to erase stored entries, and Search Memory's default lets memory content train models unless AI Data Retention is turned off (Brain is documented as outside that). A careful user should delete entries and check retention settings.

### Gaps
- No hands-on report from The Verge, TechCrunch or similar outlets on Brain was found in this pass. A Decrypt-style piece syndicated on Yahoo ("Perplexity's AI Agent Now Has a Brain That Learns From Its Own Mistakes") returned 403 — [Yahoo Tech](https://tech.yahoo.com/ai/perplexity-ai/articles/perplexitys-ai-agent-now-brain-194721920.html)
- No regulator or privacy-advocate statement on Brain was found.
