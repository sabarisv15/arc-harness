"""todo_write — the agent's task list for multi-step work (Claude Code TodoWrite / TaskCreate pattern).

Claude Code turns its task list off only for its newest Claude models and keeps it on for unrecognised models
(code.claude.com tools reference, docs/17), so the open model here gets one. The whole list is sent each time and
replaces the old one; it is kept in the session state and re-sent after a context summary.
"""
from __future__ import annotations

from typing import Any, Dict, List

from .base import tool, ToolContext

STATUSES = ("pending", "in_progress", "completed")
MARK = {"pending": "[ ]", "in_progress": "[>]", "completed": "[x]"}


def render(todos: List[Dict[str, str]]) -> str:
    return "\n".join(f"{MARK.get(t['status'], '[ ]')} {t['content']}" for t in todos)


# ARCNAVE-DESKTOP: "a greeting or plain conversation" from the Claude Code TodoWrite rule (skip for conversational requests)
@tool("todo_write", "Write your task list for this chat: the whole list each time, which replaces the previous one. "
      "Use it for work with three or more steps, so you and the user can see what is done and what is left; skip it "
      "for a simple question, a greeting or plain conversation. Keep exactly one item in_progress while you work, mark an item completed as soon as "
      "it is done (not in a batch at the end), and add items you discover on the way. Items are short imperative "
      "phrases, e.g. 'Extract KVB rows to transactions.xlsx'.",
      {"type": "object", "properties": {"todos": {"type": "array", "description": "the complete task list", "items": {
          "type": "object", "properties": {"content": {"type": "string", "description": "the task, a short phrase"},
                                           "status": {"type": "string", "enum": list(STATUSES)}},
          "required": ["content", "status"]}}},
       "required": ["todos"]}, read_only=True)
async def todo_write(ctx: ToolContext, todos: List[Dict[str, Any]]) -> str:
    clean = []
    for t in todos or []:
        if not isinstance(t, dict) or not str(t.get("content", "")).strip():
            continue
        st = str(t.get("status", "pending"))
        clean.append({"content": str(t["content"]).strip()[:200], "status": st if st in STATUSES else "pending"})
    if not clean:
        return "[error] todos is empty; send the whole list, each item with content and status."
    ctx.extra["todos"] = clean[:30]
    if ctx.events is not None:
        ctx.events.emit(ctx.session_id, "todo", todos=ctx.extra["todos"])
    busy = sum(t["status"] == "in_progress" for t in clean)
    note = "" if busy <= 1 else f"\n[note] {busy} items are in_progress; keep one at a time."
    done = sum(t["status"] == "completed" for t in clean)
    return f"Task list saved ({done}/{len(clean)} done):\n{render(ctx.extra['todos'])}{note}"
