# Research checkpoint: COMPLETE (2026-10-29)

**Status: finished. The final index is [13-index-and-gaps.md](13-index-and-gaps.md), with 12,156 rule rows and 2,650 action rows. The watchdog cron is deleted. Nothing further runs. The limits that remain are listed in the index under "Known coverage limits".**

# (history) Research checkpoint: resume here after a usage-limit reset

Owner's order (2026-10-29): a military-discipline deep research of every Anthropic source on skills, tools, system
prompts, harness behaviour and settings, for both Claude Code and general Claude (claude.ai, Cowork). Every line is read
(rule 1), and each rule is compared with D:\arcnave-harness (rule 2). Everything is saved line by line in this folder, and
research continues until no further round is needed. If the usage limit stops the work, continue from exactly where it
stopped.

## Auto-resume
A watchdog in this session runs every 20 minutes (at :07, :27 and :47; session-only, expires after 7 days). It reads this
file, restarts the agent of any unfinished cluster whose agent has stopped, then moves on to round 2. After a usage
limit resets, the next run picks the work up. The session must stay open and the laptop awake.

## After the laptop was switched off (owner's plan for the usage limit)
When the laptop shuts down, the session's background agents and the watchdog stop with it. The files stay. On restart:
1. The owner opens this same Claude session and sends any message (for example "continue").
2. Check that the scratchpad `inv` folder still exists:
   C:\Users\HAI\AppData\Local\Temp\claude\D--seva1stchallenge\b45322f9-4920-4082-a398-77fcb56746f2\scratchpad\inv
   If it is missing, copy it back from the mirror at D:\anthropic-research-cache\inv. The watchdog refreshes that mirror on
   every run.
3. Re-create the watchdog cron: every 20 minutes, the same steps as under "Auto-resume".
4. For every cluster not DONE, start a fresh agent from its file's `## Checkpoint`. Helper part files that some agents
   keep (for example inv/ENG2_part_evals.md, inv/SDK-parts/, inv/CC1parts/, inv/gh2_parts/, inv/parts_MA/) hold finished
   work and must be merged, not redone.
5. Before reporting, update the cluster status table below from each file's checkpoint.

## How to resume
1. Read [_BRIEF.md](_BRIEF.md) (agent rules) and [00-inventory.md](00-inventory.md) (sources and clusters).
2. For each cluster below that is not DONE, open its output file and read its `## Checkpoint` section at the top. Start a
   fresh agent with the brief and the cluster row, and tell it to continue from that checkpoint: skip the finished
   sources, append to the same file, and keep the checkpoint updated.
3. If a file has no checkpoint, compare its `## <Source>` headings with the cluster's source list to see what is left.
4. Raw downloads already saved: C:\Users\HAI\AppData\Local\Temp\claude\D--seva1stchallenge\b45322f9-4920-4082-a398-77fcb56746f2\scratchpad\inv\raw\<cluster>\
   Reuse them; do not download again.

## Cluster status (update as each agent reports)
| Cluster | File | Status |
|---|---|---|
| ENG1 | 01-eng-agents-context.md | DONE: 19/19 full, 494 rules, plus 2 linked sources read |
| ENG2 | 02-eng-tools-skills-evals.md | DONE: 25/25 full, 402 rules |
| CC1 | 03-cc-core.md | DONE: 32/32, 1,086 rules. Partly lossy: prompt-library and claude-directory are script-drawn content not in the saved files; errors.md account, billing and sign-in entries were read by heading only (local gap-fill pass) |
| CC2 | 04-cc-extend-settings.md | DONE (owner stop): 27 of 33 read in full, 2,763 rows, all parts merged. Partial: 02 sub-agents (tail), 15 plugin-evals. Not read: 03 agents, 21 auto-mode-config, 25 cli-reference, 26 headless |
| SDK | 05-agent-sdk.md | DONE: 32/32 full, 1,744 rules (parts merged) |
| MA | 06-managed-agents.md | DONE: 41/41 full (llms.txt lists 41, not 46), 1,108 rules |
| TOOLS | 07-platform-tools-skills.md | DONE: 35/35 full, 794 rules |
| BUILD | 08-platform-build-prompting.md | DONE: 58/58 full |
| APP | 09-claude-app.md | DONE: 70/70 full, 899 rules |
| GH1 | 10-gh-skills.md | DONE except claude-api: 19 of 20 sources read in full, 543 rules. The claude-api skill is partial, with 93 of its files not catalogued; round 2 item GH1-R2 |
| GH2 | 11-gh-cookbooks-quickstarts.md | DONE: 25/25, 488 rules. Some Managed Agents, Agent SDK and plugin files were read by heading and rule lines only (listed under its Doubts); the local gap-fill pass will cover them |
| LOG | 12-changelog-whatsnew.md | DONE but LOSSY (breaks rule 1): 234 rules. Only about 3,000 of 8,323 changelog bullets were read in full, the weekly pages' feature bodies were not read, and only 123/346 platform notes were read. Round 2 needed. |

## Round 2
**Owner's order (2026-10-29, afternoon): stop full re-reads, because they burn tokens. Each round-2 agent finalizes from what it has already read. Remaining gaps are filled by one targeted pass that reads only the local raw text of the headings listed in _COVERAGE.md. After that comes the index. No new downloads.**
**Owner's order (same day): only research that relates to our harness. Anything outside the harness is dropped: MCP/plugins, agent view/teams, routines, client UI and the API surface. The gap-fill pass and the index cover harness-relevant items only.**

Started 2026-10-29 after the limit reset. Each item writes its own file:
| Item | File | Status |
|---|---|---|
| LOG-R2a, changelog lines 1-3174 (2.1.312 to 2.1.273) | 12a-log-r2-a.md | STOPPED BY OWNER at line 1689: 1-1689 read in full, 62 new rows plus about 95 round-1 IDs confirmed; 1690-3174 not re-read |
| LOG-R2b, lines 3175-6173 (2.1.273 to 2.1.186) | 12b-log-r2-b.md | STOPPED BY OWNER at line 4262: 3175-4262 read in full, 128 rules; 4263-6173 not re-read |
| LOG-R2c, lines 6174-9256 (2.1.186 to 2.1.74) | 12c-log-r2-c.md | STOPPED BY OWNER at line 7364: 6174-7364 read in full, 115 rules; 7365-9256 not re-read |
| LOG-R2d, lines 9257-12313 (2.1.74 to oldest) | 12d-log-r2-d.md | STOPPED BY OWNER at line 10649: 9257-10649 read in full, 103 new rules; 10650-12313 not re-read |
| LOG-R2e, weekly pages in full plus all platform notes | 12e-log-r2-e.md | DONE: 25 weekly pages read in full, 201 rules; platform notes skipped by owner order (round 1 LOG-03 rows stand) |
| GH1-R2, claude-api skill (93 files) | 10b-gh-claude-api.md | DONE (owner scope): 9 agent-relevant files read in full, 347 rules; 85 API/SDK files skipped by owner order; shared/managed-agents-multiagent.md not read |
| CLAUDECOM, claude.com/resources and blog articles | 14-claude-com.md | ON HOLD: owner said no new research; listed in the coverage check only |
| LINKS, unassigned linked sources from every file | 15-linked-sources.md | ON HOLD: owner said no new research; listed in the coverage check only |

Item notes:
- **LOG-R2:** read every changelog bullet. Split the 8,323 bullets (inv/raw/LOG) into version-range chunks, one agent
  each. Read the weekly pages' full feature text and all 346 platform release-note bullets. Append to
  12-changelog-whatsnew.md and change its LOSSY marks to full.
- **claude.com:** some Anthropic articles now redirect to claude.com/resources/articles/ (for example
  news/context-management and engineering/building-agents-with-the-claude-agent-sdk). Pull the claude.com sitemap and
  list every agent, tool, skill or context article there and on claude.com/blog. Read the ones no cluster covered.
- **GH1-R2:** in the anthropics/skills claude-api skill, read the remaining 93 files, already downloaded under
  inv/raw/GH1/src/skills/claude-api/. The agent-relevant ones come first: prompt-audit, tool-use-concepts, prompt-caching,
  evals/*, managed-agents-outcomes, managed-agents-multiagent. Resume at GH1-20-24 and append to 10-gh-skills.md.
- **Extra sources found by GH1:** agentskills.io and its /specification page (the open Agent Skills spec), and
  anthropic.com/news/create-files.
- **Linked sources not assigned:** collect this list from every cluster file. Read whatever no cluster covered.
- Re-check every source marked LOSSY or failed in any file.

## Final step
Write 13-index-and-gaps.md: the coverage table (every source with read status and rule count), all ADOPT and CHECK items
across clusters, de-duplicated and ranked, with rule IDs, and a statement of why no further round is needed (or what still
is). Nothing is changed in the harness until the owner approves.
