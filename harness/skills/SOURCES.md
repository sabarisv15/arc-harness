# Sources of the Arcnave-written skills

Kept out of the SKILL.md files so the model never reads them (owner 2026-11-29: no other company's name in what the
model or the user sees). CLAUDE.md asks every fix to name its source; these are the sources.

| Skill | Source |
|---|---|
| browser-use | Written for Arcnave from Claude's published help on its built-in browser and Claude in Chrome (ha-16607400, ha-12012173, ha-13364135) and the order of tools in computer use (ha-14128542). Wording is ours. |
| computer-use | Written for Arcnave from Claude's published help on computer use (ha-14128542) and on working safely (ha-13364135). Wording is ours. |
| deep-research | Written for Arcnave from Anthropic's published practice: the Research help article (ha-11088861), the engineering post "How we built our multi-agent research system" (ENG1), the open research lead and subagent prompts in the Claude cookbook (`patterns/agents/prompts/research_lead_agent.md`, `research_subagent.md`) and the "Deep researcher" agent template (`managed-agents-quickstarts/deep-researcher.md`). Wording is ours. |
| page-design | Claude Code docs "Share session output as artifacts" (code.claude.com/docs/en/artifacts: built-in design skill applied to every artifact, page constraints, Google Fonts only); the artifact page contract in Claude Code v2.1.328 (Piebald extraction of its prompts, read for behaviour only, not copied): load the design skill before writing, check at most once and fix once, at most one sentence about the design, never claim a page works without seeing it. Section 1 points to the Apache-licensed frontend-design skill (Anthropic blog "Improving frontend design through skills", 2025-11-12). The panel rules are Arcnave's own: apps/web/js/sandbox.js pageCsp/pageSrcdoc, apps/web/harness/js/artifacts2.js. |

The Anthropic Apache-2.0 skills (see ANTHROPIC_THIRD_PARTY_NOTICES.md) were changed on 2026-11-29 only to take
out mentions of the vendor's product names (algorithmic-art, canvas-design, doc-coauthoring, frontend-design,
skill-creator, web-artifacts-builder); skill-creator lost its two sections for other products' environments.
