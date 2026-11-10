"""Core tools (Perplexity: small set of core tools; skills add the rest).

Each tool: name, OpenAI-style JSON schema, and an async `run(ctx, **args)`
returning a string observation. Tools never raise to the model; errors are
returned as text so the loop stays deterministic.
"""
from .base import Tool, ToolContext, ToolRegistry, default_registry  # noqa: F401
from . import fs, shell, docs, skill, user, browser, todo, web, search, transcribe, animation, picture  # noqa: F401

# ARCNAVE-DESKTOP 2026-11-01: transcribe_pages is not offered (the module stays registered). Claude reads PDF pages
# as images and has no transcription tool (BUILD-25); on the E-waste register it took ~14 min against 2-3 min for the
# page images with the same answer, and the model still chose it 1 run in 3 despite the skill's default.
AGENT_TOOLS = ["bash", "read", "write", "edit", "grep", "glob", "view_pages", "load_skill",
               "todo_write", "ask_user",
               "confirm_action", "run_subagent", "wide_research", "check_page",     # check_page: only with settings.browser.python
               "web_fetch",                                                          # web_fetch: only with settings.web.fetch_enabled
               "web_search",                                                         # web_search: only with settings.web.search_url
               "render_animation",                                                   # render_animation: only with settings.manim.python
               "make_picture"]                                                       # make_picture: only with fixes.picture_job + browser
