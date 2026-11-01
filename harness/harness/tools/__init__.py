"""Core tools (Perplexity: small set of core tools; skills add the rest).

Each tool: name, OpenAI-style JSON schema, and an async `run(ctx, **args)`
returning a string observation. Tools never raise to the model; errors are
returned as text so the loop stays deterministic.
"""
from .base import Tool, ToolContext, ToolRegistry, default_registry  # noqa: F401
from . import fs, shell, docs, skill, user, browser, todo, web, transcribe  # noqa: F401

AGENT_TOOLS = ["bash", "read", "write", "edit", "grep", "glob", "view_pages", "transcribe_pages", "load_skill",
               "todo_write", "ask_user",
               "confirm_action", "run_subagent", "wide_research", "check_page",     # check_page: only with settings.browser.python
               "web_fetch"]                                                          # web_fetch: only with settings.web.fetch_enabled
