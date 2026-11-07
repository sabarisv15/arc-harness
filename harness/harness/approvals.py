"""Approval gate: pauses the loop until the user answers (UI) or a policy decides.

Modes
  interactive : emit `approval_request` event, wait for /approve POST (UI), timeout -> denied
  auto_allow  : dev/eval only (ARCNAVE_AUTO_APPROVE=1); gates.always_ask actions are still asked (interactive path)
  deny_all    : headless default when nobody can answer
"""
from __future__ import annotations

import asyncio
import os
import re
import uuid
from typing import Any, Dict, List, Optional

from .config import settings
from .events import bus

_DESTRUCTIVE = re.compile(r"\b(rm\s+-rf?|rm\s+|rmdir|shred|mkfs|dd\s+if=|git\s+push|git\s+reset\s+--hard|curl|wget|ssh|scp|mail|sendmail|systemctl|kill\s+-9|chmod\s+777|truncate)\b", re.I)
# deletes written in Python or find, which the shell words above miss (inside /work the per-message git commit still
# allows a restore; this asks first)
_DELETE_CODE = re.compile(r"(os\.(remove|unlink|rmdir|removedirs)\s*\(|shutil\.rmtree\s*\(|\.unlink\s*\(|\.rmdir\s*\(|\bfind\b[^|;&]*\s-delete\b)")
_YES = ("yes", "y", "approve", "approved", "allow", "ok", "true", "1", "always")
# gates.always_ask categories (asked even in auto_allow). delete_upload: a delete that names the uploaded documents
# (/work/docs/..., uploads/); send: mail / sendmail.
_UPLOAD_PATH = re.compile(r"(?:/work/|(?<![\w.-]))docs/|(?<![\w.-])uploads?/|/uploads?\b")
# own word match: _DESTRUCTIVE's trailing \b misses `rm /abs/path` (no word boundary between the space and "/")
_DELETE_WORD = re.compile(r"(?<![\w.-])(rm|rmdir|shred|truncate|unlink)\s")
_SEND_WORD = re.compile(r"(?<![\w.-])(mail|sendmail)\s")
_ALWAYS_PREFIX = {"delete_upload": "deletes uploaded documents", "send": "send"}


def _always_category(cmd: str) -> Optional[str]:
    always = getattr(settings().gates, "always_ask", None) or []
    if not always:
        return None
    if "send" in always and _SEND_WORD.search(cmd):
        return "send"
    deletes = bool(_DELETE_WORD.search(cmd)) or bool(_DELETE_CODE.search(cmd))
    if "delete_upload" in always and deletes and _UPLOAD_PATH.search(cmd):
        return "delete_upload"
    return None


def is_always_ask(action: str) -> bool:
    """True for an action text made by needs_approval for a gates.always_ask category."""
    always = getattr(settings().gates, "always_ask", None) or []
    return any(c in always and str(action).startswith(p + ":") for c, p in _ALWAYS_PREFIX.items())


def _approved(ans: Any) -> bool:
    """A confirm is approved only by True or an explicit yes: "no", "deny" or any other text is a denial."""
    if isinstance(ans, bool):
        return ans
    return isinstance(ans, str) and ans.strip().lower() in _YES


class ApprovalGate:
    def __init__(self, mode: Optional[str] = None, timeout_s: Optional[float] = None):
        self.mode = mode or ("auto_allow" if os.environ.get("ARCNAVE_AUTO_APPROVE") == "1" else "interactive")
        # 2026-11-06: no time limit by default (Agent SDK user-input docs: approval and question callbacks "can stay
        # pending indefinitely"; audit 02 N06-17). A user who stepped away came back to a step denied after 600 s.
        # The run's Stop still ends a waiting request; a caller can pass a limit (tests, benchmarks).
        self.timeout_s = timeout_s
        self._pending: Dict[str, asyncio.Future] = {}
        # request id -> (root session, kind): /approve may check that the answer comes from the session that asked
        # (Agent SDK secure deployment: a permission answer belongs to its own session; audit 2026-11-07 F22), and a
        # cancelled run resolves its waiting requests instead of leaving them pending forever (F07)
        self._owner: Dict[str, tuple] = {}
        self._parent: Dict[str, str] = {}            # subagent session id -> the session that started it
        # ARCNAVE-DESKTOP: (session, kind) the user allowed for the rest of the chat. Claude Code's prompt offers "Yes,
        # and don't ask again" next to Yes / No; here the kinds are "bash" (commands) and "edit" (changing their files).
        self._always: set = set()

    def always_allowed(self, session_id: str, kind: str) -> bool:
        return (self._root(session_id), kind) in self._always

    # ---- subagent requests reach the user (Managed Agents: a subagent's permission request is cross-posted to the
    # primary thread with the originating thread id; Claude Code agent teams: the prompt appears in the lead session)
    def link(self, child: str, parent: str) -> None:
        """Called when a subagent starts: its approval events are also emitted on the session the user is watching."""
        if child and parent and child != parent:
            self._parent[child] = parent

    def _root(self, session_id: str) -> str:
        seen = {session_id}
        while session_id in self._parent and self._parent[session_id] not in seen:
            session_id = self._parent[session_id]
            seen.add(session_id)
        return session_id

    def _emit(self, session_id: str, etype: str, **data: Any) -> None:
        bus.emit(session_id, etype, **data)
        root = self._root(session_id)
        if root != session_id:                       # the user's stream: same event, plus the originating subagent
            bus.emit(root, etype, subagent=session_id, **data)

    # ---- classification used by the orchestrator before executing a tool ----
    @staticmethod
    def needs_approval(tool_name: str, args: Dict[str, Any]) -> Optional[str]:
        cats = settings().gates.require_approval_for
        if tool_name == "bash":
            cmd = str(args.get("cmd", ""))
            cat = _always_category(cmd)
            if cat:                                  # gates.always_ask: asked whatever require_approval_for says
                return f"{_ALWAYS_PREFIX[cat]}: {cmd[:120]}"
            m = _DESTRUCTIVE.search(cmd)
            if m:
                word = m.group(0).strip().split()[0].lower()
                # each word is judged by its own category only: without "network" (the allowlist proxy decides),
                # curl is not a "destructive command"
                if word in ("curl", "wget", "ssh", "scp"):
                    if "network" in cats:
                        return f"network access: {cmd[:120]}"
                elif word in ("mail", "sendmail"):
                    if "send" in cats:
                        return f"send: {cmd[:120]}"
                elif "delete" in cats:
                    return f"destructive command: {cmd[:120]}"
            if _DELETE_CODE.search(cmd) and "delete" in cats:
                return f"deletes files: {cmd[:120]}"
        return None

    async def confirm(self, session_id: str, action: str, details: str = "", force: bool = False,
                      always_key=None) -> bool:
        """always_key: a kind ("edit") or, for bash, a list of command-prefix keys ("bash:npm run"); "always" saves each
        one (Claude Code saves "don't ask again" per command, one rule per subcommand: permissions docs)."""
        # Claude Code: some prompts appear in every permission mode. An always_ask action skips auto_allow and waits
        # for a person (interactive path below; nobody answering = denied at the timeout). deny_all still denies.
        # force=True: a PreToolUse hook's "ask" decision prompts even in auto mode (CC2-08-589).
        if self.mode == "auto_allow" and not force and not is_always_ask(action):
            bus.emit(session_id, "approval_auto", action=action, details=details, approved=True)
            return True
        if self.mode == "deny_all":
            bus.emit(session_id, "approval_auto", action=action, details=details, approved=False)
            return False
        rid = uuid.uuid4().hex[:10]
        fut: asyncio.Future = asyncio.get_running_loop().create_future()
        self._pending[rid] = fut
        self._owner[rid] = (self._root(session_id), "confirm")
        extra: Dict[str, Any] = {}
        if always_key:
            # the UI names what "always" would allow (Claude Code: "Yes, and don't ask again for: npm test *" names the
            # command prefix the rule covers; permissions docs, "Permission system")
            extra = {"allow_always": True,
                     "always_keys": [always_key] if isinstance(always_key, str) else list(always_key)}
        self._emit(session_id, "approval_request", request_id=rid, action=action, details=details, kind="confirm",
                   **extra)
        try:
            ans = await asyncio.wait_for(fut, timeout=self.timeout_s)
        except asyncio.TimeoutError:
            ans = False
        finally:
            self._pending.pop(rid, None)
            self._owner.pop(rid, None)
        ok = _approved(ans)
        if ok and always_key and isinstance(ans, str) and ans.strip().lower() == "always":
            for k in ([always_key] if isinstance(always_key, str) else list(always_key)):
                self._always.add((self._root(session_id), k))
        self._emit(session_id, "approval_result", request_id=rid, approved=ok)
        return ok

    async def ask(self, session_id: str, question: str, options: List[str], multi_select: bool = False,
                  header: str = "", details: str = "") -> Optional[str]:
        """One question (ask_user asks several one after another). The event keeps its original fields; multi_select
        and header are added only when set. Any answer text is accepted (the implicit "Other" row)."""
        if self.mode != "interactive":
            return None
        rid = uuid.uuid4().hex[:10]
        fut: asyncio.Future = asyncio.get_running_loop().create_future()
        self._pending[rid] = fut
        self._owner[rid] = (self._root(session_id), "question")
        extra: Dict[str, Any] = {}
        if multi_select:
            extra["multi_select"] = True
        if header:
            extra["header"] = header
        self._emit(session_id, "approval_request", request_id=rid, action=question, details=details, options=options,
                   kind="question", **extra)
        try:
            ans = await asyncio.wait_for(fut, timeout=self.timeout_s)
        except asyncio.TimeoutError:
            ans = None
        finally:
            self._pending.pop(rid, None)
            self._owner.pop(rid, None)
        self._emit(session_id, "approval_result", request_id=rid, answer=ans)
        return ans

    def resolve(self, request_id: str, value: Any, session_id: Optional[str] = None) -> bool:
        """Answer a waiting request. With session_id, only the session that asked (or its parent chat) may answer."""
        fut = self._pending.get(request_id)
        if fut is None or fut.done():
            return False
        if session_id is not None:
            owner = self._owner.get(request_id)
            if owner is not None and owner[0] != self._root(session_id):
                return False
        fut.set_result(value)
        return True

    def pending_for(self, session_id: str) -> List[str]:
        root = self._root(session_id)
        return [rid for rid, (own, _) in self._owner.items() if own == root and rid in self._pending]

    def cancel_session(self, session_id: str) -> int:
        """A stopped or evicted run: its waiting confirms become denials and its questions unanswered, so nothing waits
        forever (Agent SDK: an interrupted turn ends; audit 2026-11-07 F07). Returns how many were resolved."""
        n = 0
        for rid in self.pending_for(session_id):
            fut = self._pending.get(rid)
            if fut is not None and not fut.done():
                fut.set_result(False if self._owner[rid][1] == "confirm" else None)
                n += 1
        return n


gate = ApprovalGate()
