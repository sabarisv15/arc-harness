# Local coverage check (round 1 finished clusters)

Every heading in each saved raw source (no downloads) is compared with the section ledgers and rule Section columns of its cluster file. Page titles, chapter labels, site footers, dates and boilerplate that appears in 5 or more pages of a cluster are skipped. The match is fuzzy (60% word overlap), so an 'unmatched' heading may still be covered under another name. Each one is checked by hand or by a gap-fill pass that reads only the local raw text.

```
== ENG1 (01-eng-agents-context.md): 22 raw files, 206 headings, 177 matched, 29 unmatched
  agents-judgment-calls.txt: 5/7 matched; unmatched: Chapter 01: Study design | How AI agents shape experts’ judgment calls
  building-agents-with-the-claude-agent-sdk.txt: 19/23 matched; unmatched: Manage costs and demonstrate ROI for Claude Code on Google Cloud | Building agents: When to fold subagents into your main agent loop | Redesigning source control at Anthropic | How an Anthropic BDR in Japan runs his day with Claude Managed Agents
  building-c-compiler.txt: 11/12 matched; unmatched: Building a C compiler with a team of parallel Claudes
  building-effective-agents.txt: 18/19 matched; unmatched: Chapter 01: What are agents?
  claude-think-tool.txt: 12/16 matched; unmatched: Chapter 01: What is the "think" tool? | The "think" tool: Enabling Claude to stop and think in complex tool use situations | Claude 3.7 Sonnet's performance on the "Airline" domain of the Tau-Bench eval | Claude 3.7 Sonnet's performance on the "Retail" domain of the Tau-Bench eval
  context-management.txt: 4/8 matched; unmatched: Smart reports, surveys, and pooled group budgets for Claude Enterprise | IDC brings Quanta into Claude and adopts Claude across the company | Introducing artifacts for legal work | Claude for Financial Advisors
  harness-design-long-running-apps.txt: 11/12 matched; unmatched: Harness design for long-running application development
  long-running-claude.txt: 7/9 matched; unmatched: Chapter 01: The premise | Long-running Claude for scientific computing
  managed-agents.txt: 5/6 matched; unmatched: Scaling Managed Agents: Decoupling the brain from the hands
  measuring-agent-autonomy.txt: 11/13 matched; unmatched: Measuring AI agent autonomy in practice | Tool-use clusters with high risk or autonomy
  multi-agent-research-system.txt: 8/9 matched; unmatched: How we built our multi-agent research system
  multiagent-systems.txt: 4/6 matched; unmatched: Chapter 01: Measuring coordination | Patterns and problems in emerging multiagent systems
  prompting-long-context.txt: 6/7 matched; unmatched: Prompt engineering for Claude's long context window
  trustworthy-agents.txt: 7/8 matched; unmatched: Chapter 01: How agents work
  yes-claude-can-do-nine-loops.txt: 6/8 matched; unmatched: Chapter 01: The challenge | Yes, Claude can do Nine Loops
== ENG2 (02-eng-tools-skills-evals.md): 25 raw files, 307 headings, 273 matched, 34 unmatched
  a-postmortem-of-three-recent-issues.txt: 9/10 matched; unmatched: A postmortem of three recent issues
  advanced-tool-use.txt: 21/26 matched; unmatched: Introducing advanced tool use on the Claude Developer Platform | 1. Mark tools as callable from code | 2. Claude writes orchestration code | 3. Tools execute without hitting Claude's context | 4. Only final output enters context
  AI-resistant-technical-evaluations.txt: 10/11 matched; unmatched: Designing AI-resistant technical evaluations
  april-23-postmortem.txt: 4/5 matched; unmatched: An update on recent Claude Code quality reports
  claude-code-auto-mode.txt: 14/15 matched; unmatched: How we built Claude Code auto mode: a safer way to skip permissions
  claude-code-best-practices.txt: 35/37 matched; unmatched: Claude Code: Best practices for agentic coding | Claude Code best practices has moved to docs
  claude-code-expertise.txt: 16/17 matched; unmatched: Agentic coding and persistent returns to expertise
  claude-code-sandboxing.txt: 6/7 matched; unmatched: Beyond permission prompts: making Claude Code more secure and autonomous
  code-execution-with-mcp.txt: 11/12 matched; unmatched: Code execution with MCP: Building more efficient agents
  demystifying-evals-for-ai-agents.txt: 21/22 matched; unmatched: Demystifying evals for AI agents
  desktop-extensions.txt: 16/22 matched; unmatched: Desktop Extensions: One-click MCP server installation for Claude Desktop | File extension update | Step 1: Create the manifest | Step 3: Package the extension | Step 4: Test locally | For enterprises
  diff-tool.txt: 6/7 matched; unmatched: A “diff” tool for AI: Finding behavioral differences in new models
  equipping-agents-for-the-real-world-with-agent-skills.txt: 6/7 matched; unmatched: Equipping agents for the real world with Agent Skills
  eval-awareness-browsecomp.txt: 6/7 matched; unmatched: Eval awareness in Claude Opus 4.6’s BrowseComp performance
  how-we-contain-claude.txt: 13/14 matched; unmatched: How we contain Claude across products
  infrastructure-noise.txt: 5/6 matched; unmatched: Quantifying infrastructure noise in agentic coding evals
  news-skills.txt: 7/11 matched; unmatched: Smart reports, surveys, and pooled group budgets for Claude Enterprise | IDC brings Quanta into Claude and adopts Claude across the company | Introducing artifacts for legal work | Claude for Financial Advisors
  prompt-injection-defenses.txt: 4/5 matched; unmatched: Mitigating the risk of prompt injections in browser use
  property-based-testing.txt: 11/12 matched; unmatched: Finding bugs across the Python ecosystem with Claude and property-based testing
  statistical-approach-to-model-evals.txt: 5/6 matched; unmatched: A statistical approach to model evaluations
  swe-bench-sonnet.txt: 5/6 matched; unmatched: Raising the bar on SWE-bench Verified with Claude 3.5 Sonnet
== SDK (05-agent-sdk.md): 32 raw files, 847 headings, 846 matched, 1 unmatched
  python.txt: 162/163 matched; unmatched: Why use setting\_sources
== MA (06-managed-agents.md): 41 raw files, 334 headings, 334 matched, 0 unmatched
  all headings matched
== TOOLS (07-platform-tools-skills.md): 35 raw files, 569 headings, 467 matched, 102 unmatched
  agents-and-tools_agent-skills_best-practices.txt: 38/56 matched; unmatched: Visual overview: From simple to complex | Pattern 1: High-level guide with references | Pattern 2: Domain-specific organization | Pattern 3: Conditional details | Use workflows for complex tasks | [Analysis Title] | Executive summary | Key findings | Recommendations | [Analysis Title] | Executive summary | Key findings ...
  agents-and-tools_agent-skills_claude-api-skill.txt: 10/11 matched; unmatched: From the skills repository
  agents-and-tools_agent-skills_enterprise.txt: 18/19 matched; unmatched: Start specific, consolidate later
  agents-and-tools_agent-skills_overview.txt: 18/22 matched; unmatched: Level 3: Resources and code (loaded as needed) | Pre-built Agent Skills | Open-source Skills | Sharing scope
  agents-and-tools_agent-skills_quickstart.txt: 6/9 matched; unmatched: Create a spreadsheet | Create a Word document | Generate a PDF
  agents-and-tools_mcp-connector.txt: 24/38 matched; unmatched: Enable all tools with default configuration | Allowlist: enable only specific tools | Denylist: disable specific tools | Mixed: allowlist with per-tool configuration | MCP tool result block | Obtaining an access token for testing | Using the access token | Installation | Available helpers | Use MCP prompts | Use MCP resources | Key changes ...
  agents-and-tools_tool-use_advisor-tool.txt: 24/28 matched; unmatched: Mid-conversation nudge for under-calling executors | Executor-side caching | Increasing advisor calls on Opus executors | Trimming advisor output length
  agents-and-tools_tool-use_bash-tool.txt: 13/14 matched; unmatched: Development workflows
  agents-and-tools_tool-use_browser-use-sdk.txt: 23/26 matched; unmatched: Advanced example: write your own driver | Scale coordinates and size images | Use both toolsets in one request
  agents-and-tools_tool-use_browser-use-tool.txt: 21/26 matched; unmatched: Navigation and capture | Pointer | Keyboard and timing | Forms and files | Diagnostics and scripting
  agents-and-tools_tool-use_code-execution-tool.txt: 25/29 matched; unmatched: File operation responses | What’s changed | Backward compatibility | Upgrade steps
  agents-and-tools_tool-use_memory-tool.txt: 22/34 matched; unmatched: Return values | Return values | str\_replace | Return values | Directory handling | Return values | Directory handling | Return values | Directory handling | Return values | Directory handling | How the pattern works
  agents-and-tools_tool-use_programmatic-tool-calling.txt: 23/44 matched; unmatched: Step 1: Initial request | Step 2: API response with tool call | Step 3: Provide tool result | Step 4: Next tool call or completion | Step 5: Final response | Batch processing with loops | Early termination | Conditional tool selection | Data filtering | Common errors | Container expiration during tool call | Feature incompatibilities ...
  agents-and-tools_tool-use_server-tools.txt: 5/7 matched; unmatched: The server\_tool\_use block | ZDR and allowed\_callers
  agents-and-tools_tool-use_text-editor-tool.txt: 11/13 matched; unmatched: str\_replace | Example: Fixing a syntax error with the text editor tool
  agents-and-tools_tool-use_tool-combinations.txt: 3/6 matched; unmatched: Research agent: web\_search + code\_execution | Cite-then-fetch: web\_search + web\_fetch | All-in-one: computer\_use
  agents-and-tools_tool-use_tool-search-tool.txt: 17/18 matched; unmatched: HTTP errors (400 status)
  agents-and-tools_tool-use_tool-use-with-prompt-caching.txt: 3/5 matched; unmatched: cache\_control on tool definitions | defer\_loading and cache preservation
  build-with-claude_skills-guide.txt: 28/29 matched; unmatched: Listing Skills
== BUILD (08-platform-build-prompting.md): 58 raw files, 700 headings, 641 matched, 59 unmatched
  about-claude__use-case-guides__customer-support-chat.txt: 14/19 matched; unmatched: How to implement Claude as a customer service agent | Reduce long context latency with RAG | Strengthen input and output guardrails | Reduce perceived response time with streaming | Scale your chatbot
  about-claude__use-case-guides__legal-summarization.txt: 9/13 matched; unmatched: How to summarize legal documents using Claude | Perform meta-summarization to summarize long documents | Use summary indexed documents to explore a large collection of documents | Fine-tune Claude to learn from your dataset
  about-claude__use-case-guides__ticket-routing.txt: 12/16 matched; unmatched: Build and deploy your LLM support workflow | Use a taxonomic hierarchy for cases with 20+ intent categories | Use vector databases and similarity search retrieval to handle highly variable tickets | Account specifically for expected edge cases
  build-with-claude__cache-diagnostics.txt: 7/8 matched; unmatched: Threading diagnostics through a conversation loop
  build-with-claude__context-editing.txt: 26/29 matched; unmatched: What occurs during compaction | Choosing a token threshold | Custom summary prompts
  build-with-claude__files.txt: 20/25 matched; unmatched: Document blocks | Image blocks | Container upload blocks | Delete a file | Downloading a file
  build-with-claude__handling-stop-reasons.txt: 12/22 matched; unmatched: The stop\_reason field | Stop reason values | end\_turn | max\_tokens | stop\_sequence | tool\_use | pause\_turn | model\_context\_window\_exceeded | Best practices for handling stop reasons | Always check stop\_reason
  build-with-claude__pdf-support.txt: 15/18 matched; unmatched: Option 1: URL-based PDF document | Option 2: Base64-encoded PDF document | Option 3: Files API
  build-with-claude__preserved-thinking.txt: 26/27 matched; unmatched: Reference files by ID, not by a URL whose content changes
  build-with-claude__prompt-caching.txt: 31/34 matched; unmatched: TTL support | Combining with block-level caching | Understanding cache breakpoint costs
  build-with-claude__prompt-engineering__prompting-claude-haiku-5-5.txt: 7/9 matched; unmatched: Prevent early stopping in long agent prompts | Tell coding agents to verify their changes
  build-with-claude__prompt-engineering__prompting-claude-opus-4-8.txt: 8/10 matched; unmatched: Calibrating effort and thinking depth | Tone and writing style
  build-with-claude__prompt-engineering__prompting-claude-sonnet-5-5.txt: 9/10 matched; unmatched: Tool use in chat and knowledge work
  build-with-claude__prompt-engineering__prompting-claude-sonnet-5.txt: 7/9 matched; unmatched: Calibrating effort and thinking depth | Tone and writing style
  build-with-claude__refusals-and-fallback.txt: 18/19 matched; unmatched: Continuing the conversation
  build-with-claude__search-results.txt: 15/19 matched; unmatched: Example: Knowledge base tool | Example: Direct search results | Combining both methods | Mixing with other content types
  build-with-claude__thinking.txt: 22/23 matched; unmatched: Response prefill and forced tool use
  build-with-claude__vision.txt: 10/12 matched; unmatched: Base64-encoded image example | URL-based image example
  claude_api_primer.txt: 29/33 matched; unmatched: Handling results from client tools | Handling the `max_tokens` stop reason | Handling the `pause_turn` stop reason | Basic streaming request example
  test-and-evaluate__strengthen-guardrails__reduce-latency.txt: 4/5 matched; unmatched: How to reduce latency
== APP (09-claude-app.md): 73 raw files, 531 headings, 435 matched, 96 unmatched
  ha-11088861.txt: 2/6 matched; unmatched: I enabled research, but Claude doesn’t seem to be researching. What should I do? | Research isn’t pulling from my connectors. What should I do? | Does research count against usage limits differently than normal conversations? | Which model does research use?
  ha-11176164.txt: 13/15 matched; unmatched: See a message that says, "This corporate identity belongs to an Enterprise that manages access through their own Claude account"? | Custom connector not connecting or timing out?
  ha-11473015.txt: 4/14 matched; unmatched: Best practices for RAG projects | Upload comprehensive content | Use clear, descriptive filenames | Organize related content together | Reference specific documents | Will having RAG enabled on my project affect response quality? | Do I need to do anything to enable RAG? | Can I control when RAG is used? | Will my existing projects work with RAG? | Does RAG work with all Claude tools?
  ha-11817273.txt: 39/42 matched; unmatched: On Claude Mobile | Toggle search past chats and memory on/off | Importing your memory from other AI tools
  ha-12111783.txt: 21/31 matched; unmatched: Build a financial model in Excel | Generate a professional report | Convert between file formats | Extract and analyze PDF data | Perform complex analyses | How does file creation work? | How do Claude’s file creation capabilities impact usage limits? | Can Claude work with more than one file at a time? | Is file creation supported on Claude for iOS or Android? | Do artifacts work with file creation?
  ha-12512176.txt: 12/13 matched; unmatched: Skills compared to other Claude capabilities
  ha-12512180.txt: 19/29 matched; unmatched: Enable a skill shared with you directly | Install a skill from your organization's directory | Skills section not visible | Claude isn’t using a skill | Can't create or upload a skill | Skills greyed out | Upload errors | Group doesn't appear when I try to share a skill | Share button not visible | "Publish to org" button not visible
  ha-12512198.txt: 22/26 matched; unmatched: Brand Colors | Typography | Logo Usage | When to Apply
  ha-13345190.txt: 19/26 matched; unmatched: File and document management | Research and analysis | Document creation | I'm seeing "Setting up Claude's workspace" when I start Cowork; what does this mean? | Claude stopped working on my task | I'm hitting usage limits quickly | Files aren't appearing where expected
  ha-13454812.txt: 8/16 matched; unmatched: Get started with interactive connectors | Can Team and Enterprise owners control interactive connectors separately from standard connectors? | Do interactive connectors require additional permissions beyond the connector itself? | Can interactive connectors make purchases or financial transactions? | The interface isn't appearing | The connector isn't responding to interactions | I want to disable interactive connectors | I'm a developer. Where can I learn about building MCP Apps?
  ha-13730515.txt: 4/6 matched; unmatched: Will “On demand” mode miss the connectors I need? | Why does Claude sometimes add an extra message to use a connector?
  ha-14116274.txt: 8/10 matched; unmatched: Start from scratch | Use an existing folder on your computer
  ha-14479288.txt: 5/9 matched; unmatched: What happens if a member's device can't start the VM? | Does a session in the cloud have access to users' devices or our network? | Is Cowork activity captured in the Compliance API or OpenTelemetry? | Can endpoint detection (EDR) tools inspect activity inside the VM?
  ha-14552983.txt: 9/12 matched; unmatched: Five habits that stretch your usage furthest | 3. Point at files instead of pasting them | 5. Ask for a plan before big changes
  ha-14553240.txt: 11/16 matched; unmatched: Part 1 — CLAUDE.md: your project's memory | Part 2 — Prompting habits that pay off in Claude Code | 3. Scope big tasks with Plan Mode first | 4. Point at files when you already know them | 7. Correct it like a colleague, not a search engine
  ha-16761823.txt: 16/18 matched; unmatched: Get finished files back | Check in from your phone
  ha-17153992.txt: 18/23 matched; unmatched: Move between the editor's areas | Edit a slide | Present a deck | Comment on a slide | Get an overview of a deck
  ha-9519177.txt: 17/22 matched; unmatched: Star projects for quick access | From the “Projects” page | To archive a project, follow these steps | How to unarchive a project | From the “Projects” page
  ha-9547008.txt: 16/22 matched; unmatched: Send an invitation | Manage people you've invited | Artifacts that can't be shared outside your organization | Report an invitation you didn't expect | Publish a legacy artifact on Free, Pro, and Max plans | Embed a published chat artifact
  ha-9797557.txt: 9/12 matched; unmatched: For coding tasks | For writing assistance | For research and analysis
```
