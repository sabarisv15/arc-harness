"""ask_user and confirm_action — human-in-the-loop tools.

confirm_action is the mandatory checkpoint before irreversible actions
(Perplexity cloud `confirm_action` pattern). The harness also auto-gates
tool calls whose arguments look destructive (see approvals.py).

ask_user follows Claude's AskUserQuestion (code.claude.com/docs/en/tools-reference; agent-sdk/user-input): 1-4
questions per call, 2-4 options each, a short header, multi_select, and an implicit "Other" free-text answer (the
user can always type their own answer; it is relayed neutrally). The UI gets one approval_request (kind "question")
per question, asked one after another; a single question keeps the original event shape (action = the question,
options = the option labels), with multi_select / header added only when set.
"""
from __future__ import annotations

from typing import Any, Dict, List, Optional, Tuple

from .base import tool, ToolContext

MAX_QUESTIONS = 4
HEADER_MAX = 12
NO_ANSWER = "[user did not answer; proceed with the most reasonable assumption and say which one you took]"
_OTHER = ("other", "other (please specify)", "other (specify)", "something else")


def _options(raw: Any) -> Tuple[List[str], List[str], str]:
    """(labels, descriptions, error). Options may be strings or {label, description}. "Other" is implicit, so a
    model-written "Other" row is dropped."""
    labels, descs = [], []
    for o in raw or []:
        if isinstance(o, dict):
            lab, d = str(o.get("label") or o.get("value") or "").strip(), str(o.get("description") or "").strip()
        else:
            lab, d = str(o).strip(), ""
        if not lab or lab.lower() in _OTHER:
            continue
        labels.append(lab)
        descs.append(d)
    if labels and not 2 <= len(labels) <= 4:
        return labels, descs, (f"give 2-4 options per question ({len(labels)} given); the user can always type their "
                               "own answer, so do not add an 'Other' option")
    return labels, descs, ""


def _answer_text(ans: Any) -> str:
    if isinstance(ans, (list, tuple)):
        return "; ".join(str(a) for a in ans)
    return str(ans)


def _own_words(ans: Any, labels: List[str]) -> bool:
    picked = ans if isinstance(ans, (list, tuple)) else [ans]
    return bool(labels) and any(str(a).strip() not in labels for a in picked)


async def _ask_one(ctx: ToolContext, q: Dict[str, Any], labels: List[str], descs: List[str]) -> Optional[Any]:
    extra: Dict[str, Any] = {}
    if q.get("multi_select"):
        extra["multi_select"] = True
    header = str(q.get("header") or "").strip()[:HEADER_MAX]
    if header:
        extra["header"] = header
    if any(descs):
        extra["details"] = "\n".join(f"{l}: {d}" for l, d in zip(labels, descs) if d)
    if extra:
        try:
            return await ctx.approvals.ask(ctx.session_id, str(q["question"]), labels, **extra)
        except TypeError:                         # an approvals object that takes the original three arguments only
            pass
    return await ctx.approvals.ask(ctx.session_id, str(q["question"]), labels)


@tool("ask_user", "Ask the user up to 4 short questions and wait for the answers. Use it only when the choice changes "
      "the result and cannot be worked out from the message or the files (for example which of two accounts to "
      "use); for small details, pick the sensible default and say which one you chose. Give 2-4 options per "
      "question when there are a few clear choices (set multi_select=true when several can apply); the user can "
      "always type their own answer instead, so do not add an 'Other' option. For one question use question and "
      "options; for several related questions use questions. If the user does not answer, continue with the most "
      "reasonable assumption.",
      {"type": "object", "properties": {
          "question": {"type": "string", "description": "one question"},
          "options": {"type": "array", "items": {"type": "string"}, "description": "optional choices (2-4)"},
          "multi_select": {"type": "boolean", "description": "the user may pick several options", "default": False},
          "header": {"type": "string", "description": "very short label for the question (max 12 characters)"},
          "questions": {"type": "array", "maxItems": MAX_QUESTIONS, "description": "1-4 related questions, asked one after another",
                        "items": {"type": "object", "properties": {
                            "question": {"type": "string"},
                            "header": {"type": "string"},
                            "options": {"type": "array", "items": {"type": "string"}},
                            "multi_select": {"type": "boolean"}},
                            "required": ["question"]}}},
       "required": []})
async def ask_user(ctx: ToolContext, question: str = "", options=None, multi_select: bool = False, header: str = "",
                   questions=None) -> str:
    if ctx.approvals is None:
        return "[error] no user channel available; proceed with the most reasonable assumption and state it"
    qs: List[Dict[str, Any]] = []
    if questions:
        if not isinstance(questions, list):
            return "[error] questions must be a list of {question, options, multi_select, header}"
        qs = [{"question": q} if isinstance(q, str) else q for q in questions]
        for i, q in enumerate(qs, 1):             # nested items are not covered by the registry's argument check
            if not isinstance(q, dict) or not isinstance(q.get("question") or "", str):
                return (f"[error] bad arguments for ask_user: item {i} of questions must be an object with a "
                        "'question' string (and optional 'options', a list of 2-4 strings), e.g. "
                        '{"question": "Which year?", "options": ["2024", "2025"]}')
            if q.get("options") is not None and not isinstance(q["options"], (list, tuple)):
                return (f"[error] bad arguments for ask_user: 'options' in item {i} of questions must be a list of "
                        "2-4 strings")
    elif question:
        qs = [{"question": question, "options": options, "multi_select": multi_select, "header": header}]
    qs = [q for q in qs if str(q.get("question") or "").strip()]
    if not qs:
        return "[error] ask_user needs a question (or questions)"
    if len(qs) > MAX_QUESTIONS:
        return f"[error] at most {MAX_QUESTIONS} questions per call ({len(qs)} given); ask the most important ones"
    parsed = []
    for q in qs:
        labels, descs, err = _options(q.get("options"))
        if err:
            return f"[error] {err}: {q['question'][:80]}"
        parsed.append((q, labels, descs))
    if len(parsed) == 1:                          # original single-question shape and result text
        q, labels, descs = parsed[0]
        ans = await _ask_one(ctx, q, labels, descs)
        if ans is None:
            return NO_ANSWER
        text = _answer_text(ans)
        if _own_words(ans, labels):
            return f"[user answered in their own words] {text}"
        return f"[user answered] {text}"
    lines, missing = [], False
    for i, (q, labels, descs) in enumerate(parsed, 1):
        ans = None if missing else await _ask_one(ctx, q, labels, descs)
        if ans is None:
            missing = True                        # the user is away: do not wait on the rest one by one
            lines.append(f"{i}. {q['question']} -> (no answer)")
            continue
        own = " (in their own words)" if _own_words(ans, labels) else ""
        lines.append(f"{i}. {q['question']} -> {_answer_text(ans)}{own}")
    out = "[user answered]\n" + "\n".join(lines)
    if missing:
        out += "\n" + NO_ANSWER
    return out


@tool("confirm_action", "Ask the user to approve one action that cannot be undone or that reaches outside your workspace "
      "(deleting files, sending a message, publishing). Describe exactly what will happen and give the exact "
      "command or targets. Returns approved or denied; when denied, do not try another way to do the same thing. "
      "Reading files and running your own scripts do not need this tool; the application asks the user by "
      "itself where its settings require it.",
      {"type": "object", "properties": {"action": {"type": "string", "description": "one-line description of what will happen"},
                                        "details": {"type": "string", "description": "exact command/targets", "default": ""}},
       "required": ["action"]})
async def confirm_action(ctx: ToolContext, action: str, details: str = "") -> str:
    if ctx.approvals is None:
        return "[denied] no approval channel available"
    ok = await ctx.approvals.confirm(ctx.session_id, action, details)
    ctx.extra.setdefault("approvals", []).append({"action": action, "approved": bool(ok)})
    return "[approved] you may proceed with exactly this action" if ok else "[denied] do not perform this action; choose an alternative or finish"
