"""Context manager: assembles messages for each step and keeps the prompt
under the ~100K effective window of Qwen3.8-27B.

Policy (JetBrains "Complexity Trap" hybrid + Perplexity compaction):
  1. Observation masking: tool outputs older than the last N turns are
     replaced by a one-line stub ("[tool output masked: bash, 2.3K tokens]").
     Cheap, halves cost, no quality loss in their SWE-agent study.
  2. LLM summary: only when still above `summarize_after_tokens`; the
     summary keeps task/plan/files/last error verbatim.
Prefix-cache friendliness: system prompt + skills index are the first
two messages and never change inside a session; compaction only rewrites
the middle.
"""
from __future__ import annotations

import copy
import re
from typing import Any, Dict, List, Optional, Tuple

from .config import settings
from .llm import estimate_tokens, VLLMClient
from . import prompts


# Anthropic context editing (clear_tool_uses_20250919): the cleared result's placeholder keeps the call record (the
# assistant message with the call stays) and tells the model how to get the content back: the saved /spill path when the
# output was spilled to a file, else re-running the call.
CLEARED_FMT = "[tool result cleared to save context: {name}, ~{tokens} tokens. {how}]"
CLEARED_RERUN = "The call above is kept; run it again if you need the output."
CLEARED_SPILL = "The full output is saved at {path}; read it from there if you need it."
_SPILL_PATH = re.compile(r"saved to (/spill/\S+?\.txt)")
# loaded skill instructions stay in context (agentskills.io client guide: protect skill content from pruning)
PROTECTED_TOOLS = {"load_skill"}
# docs/18 "Images in tool results": an image a tool attached is kept in context as an image_url part with private
# "_label" / "_tokens" keys (llm.normalize_messages strips "_" keys before sending). Older images become this stub.
IMAGE_STUB_FMT = "[image removed to save context: {label}. View it again if you need it.]"
SUMMARY_PREFIX = "[Conversation summary of earlier steps]"
AUTO_SUMMARY_TOKENS = 4096        # output cap of one auto-compaction summary call (old path: 1,200)
THRASH_ROW, THRASH_MIN_FRAC = 3, 0.10   # 3 compactions in a row that free < 10% of the window -> stop
ATTACHED_KEEP_MESSAGES = 12             # attached page images stay this many messages, then prune like viewed images


class CompactionThrashing(RuntimeError):
    """Claude Code: if the context refills right after each summary, auto-compaction "stops ... after a few attempts"
    and raises an error instead of looping (how-claude-code-works)."""


def _is_image_part(part: Any) -> bool:
    return isinstance(part, dict) and part.get("type") in ("image_url", "image")


def image_stub(part: Dict[str, Any]) -> Dict[str, Any]:
    return {"type": "text", "text": IMAGE_STUB_FMT.format(label=part.get("_label") or "image")}


def stub_images(messages: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
    """Copy of messages with every image part replaced by its text stub (saved state never stores image bytes)."""
    out = []
    for m in messages:
        c = m.get("content")
        if isinstance(c, list) and any(_is_image_part(p) for p in c):
            m = dict(m)
            m["content"] = [image_stub(p) if _is_image_part(p) else p for p in c]
        out.append(m)
    return out


# Claude Code 2.1.21 / 2.1.296 (LOG-01-140, LOG-01-501): a tool call cut off by a stop or a crash is kept and answered with a
# result that says it was interrupted and its outcome is unknown, not "rejected by the user" and not an empty success
INTERRUPTED_RESULT = ("[interrupted: this tool call did not finish because the run was stopped or crashed. Its outcome is "
                      "unknown; it may or may not have changed something. Check before relying on it or repeating it.]")


def repair_open_tool_calls(messages: List[Dict[str, Any]], text: str = INTERRUPTED_RESULT) -> int:
    """Give every assistant tool call that has no tool result one (inserted right after the results the step already has),
    so the history is valid for the chat template and the server (LOG-01-140, LOG-01-242, SDK-32-44). Edits `messages` in
    place; returns how many results were added. A call with a result is not touched."""
    added, i = 0, 0
    while i < len(messages):
        m = messages[i]
        i += 1
        if m.get("role") != "assistant" or not m.get("tool_calls"):
            continue
        done = set()
        while i < len(messages) and messages[i].get("role") == "tool":
            done.add(messages[i].get("tool_call_id"))
            i += 1
        for tc in m["tool_calls"]:
            cid = tc.get("id")
            if cid in done:
                continue
            done.add(cid)
            messages.insert(i, {"role": "tool", "tool_call_id": cid, "name": (tc.get("function") or {}).get("name", "tool"),
                                "content": text})
            i += 1
            added += 1
    return added


def _msg_tokens(m: Dict[str, Any]) -> int:
    c = m.get("content")
    if isinstance(c, list):
        n = 0
        for part in c:
            if part.get("type") == "text":
                n += estimate_tokens(part.get("text", ""))
            else:
                n += int(part.get("_tokens") or 1200)   # the tool's estimate; 1,200 = old placeholder cost
        return n + 4
    n = estimate_tokens(c or "")
    for tc in m.get("tool_calls") or []:
        n += estimate_tokens(str(tc.get("function", {}).get("arguments", "")))
    if m.get("reasoning_content"):
        # llm.normalize_messages sends stored thinking back on every assistant turn (as `reasoning` and
        # `reasoning_content`), whatever keep_loop_thinking says, so it is always counted (audit 2026-11-07 F16)
        n += estimate_tokens(m["reasoning_content"])
    return n + 4


class Context:
    def __init__(self, system_prompt: str, skills_index: str = "", memory: str = ""):
        self.system = system_prompt
        self.skills_index = skills_index
        self.memory = memory
        self.messages: List[Dict[str, Any]] = []      # conversation after the system block
        self.compactions = 0
        self.masked = 0
        self.cleared = 0
        self._thrash = 0                              # auto-compactions in a row that freed too little
        self._clear_warned = False                    # O: the warning before the next tool-result clear was sent
        # real size anchor (Pi calculateContextTokens): server-counted tokens of the last request covering
        # messages[:n]; messages appended after it are estimated. Any rewrite of the history drops the anchor.
        self._anchor: Optional[Tuple[int, int]] = None

    # ---------------- assembly ----------------
    def system_messages(self) -> List[Dict[str, Any]]:
        sys = self.system
        if self.skills_index:
            sys += "\n\n" + self.skills_index
        out = [{"role": "system", "content": sys}]
        if self.memory:
            out.append({"role": "system", "content": prompts.memory_block(self.memory)})
        return out

    def build(self, extra_notes: Optional[List[str]] = None) -> List[Dict[str, Any]]:
        msgs = self.system_messages() + copy.deepcopy(self.messages)
        for note in extra_notes or []:
            msgs.append({"role": "system", "content": note})
        return msgs

    def total_tokens(self) -> int:
        """Context size: the server's count for the anchored prefix + estimates for newer messages,
        or the estimate of everything when no anchor is valid."""
        if self._anchor and self._anchor[0] <= len(self.messages):
            n, real = self._anchor
            return real + sum(_msg_tokens(m) for m in self.messages[n:])
        return self.estimated_tokens()

    def estimated_tokens(self) -> int:
        return sum(_msg_tokens(m) for m in self.system_messages() + self.messages)

    def set_anchor(self, n_messages: int, prompt_tokens: int) -> None:
        """Record the server's prompt_tokens for a request built from messages[:n_messages] (it also covers the
        tool schemas and that request's notes, so it errs high)."""
        if prompt_tokens > 0:
            self._anchor = (n_messages, int(prompt_tokens))

    def drop_anchor(self) -> None:
        self._anchor = None

    def anchored(self) -> bool:
        return bool(self._anchor and self._anchor[0] <= len(self.messages))

    def anchor_tokens(self) -> int:
        """Server-counted size of the unchanged prefix since the last request (what vLLM's prefix cache can reuse)."""
        return self._anchor[1] if self.anchored() else 0

    # ---------------- mutation ----------------
    def add_user(self, text: str) -> None:
        # 2026-11-06 keep_prior_thinking: Claude 5.x keeps every prior turn's thinking ("Keep all prior turns", thinking
        # docs, preservation by model) and integrations must be append-only (preserved-thinking docs); dropping it here
        # rewrote the history from the first assistant turn, so every follow-up re-read the conversation (37 times in the
        # app log), and a message typed mid-run also wiped the running tool loop's thinking.
        if settings().fixes.keep_loop_thinking and not settings().fixes.keep_prior_thinking:
            self.drop_turn_thinking()
        self.messages.append({"role": "user", "content": text})

    def drop_turn_thinking(self) -> int:
        """N (BUILD-01-16): a new user message closes the finished turn, so its thinking is dropped; a new thinking block
        starts. Returns tokens freed."""
        idx = [i for i, m in enumerate(self.messages) if m.get("role") == "assistant" and "reasoning_content" in m]
        if not idx:
            return 0
        self._invalidate_from(idx[0])
        saved = 0
        for i in idx:
            saved += estimate_tokens(self.messages[i].pop("reasoning_content"))
        return saved

    def add_assistant(self, content: str, tool_calls: Optional[List[Dict[str, Any]]] = None, reasoning: str = "") -> None:
        m: Dict[str, Any] = {"role": "assistant", "content": content or ""}
        if tool_calls:
            m["tool_calls"] = tool_calls
        if reasoning:
            # N: the step's thinking goes back whole within the turn (BUILD-01-14); otherwise only 4,000 characters
            m["reasoning_content"] = reasoning if settings().fixes.keep_loop_thinking else reasoning[:4000]
        self.messages.append(m)

    def add_tool_result(self, call_id: str, name: str, result: str) -> None:
        self.messages.append({"role": "tool", "tool_call_id": call_id, "name": name, "content": result})

    def add_note(self, note: str) -> None:
        """Keep a harness note in the history at the point it was sent (Claude form: text after the tool results, earlier
        copies kept, never deleted), so the model keeps seeing it and the prompt prefix stays byte-identical for vLLM's
        prefix cache. A note identical to the message just before it is not added twice."""
        last = self.messages[-1] if self.messages else None
        if last is not None and last.get("role") == "system" and last.get("content") == note:
            return
        self.messages.append({"role": "system", "content": note})

    def _last_user_index(self) -> int:
        """Index of the latest user message (a typed message, not an image or attached-pages turn); -1 if none."""
        for i in range(len(self.messages) - 1, -1, -1):
            m = self.messages[i]
            if m.get("role") == "user" and isinstance(m.get("content"), str):
                return i
        return -1

    @staticmethod
    def _is_note(m: Dict[str, Any]) -> bool:
        """A stored harness note (add_note): a system message that is not a conversation summary."""
        return m.get("role") == "system" and not str(m.get("content", "")).startswith("[Conversation summary")

    def _tail_start(self, keep_last: int) -> int:
        """Index where the kept tail begins: the last `keep_last` messages that are not stored notes, plus the notes that
        sit among or after them, in their original order. A stored note must not use up a tail slot - a trailing note
        would otherwise push the last assistant / tool pair out of the tail (overflow recovery, compaction)."""
        n, i = 0, len(self.messages)
        while i > 0 and n < keep_last:
            i -= 1
            if not self._is_note(self.messages[i]):
                n += 1
        return i

    def add_images(self, tool_name: str, images: List[Dict[str, Any]]) -> Dict[str, Any]:
        """docs/18 "Read: images": the images a tool attached (ToolContext.extra["attach_images"]: mime, data bytes,
        label, tokens) go into the agent's own context as ONE user message after the tool result, labelled
        "Image k:" before each image (Claude vision advice). Returns the message."""
        import base64
        parts: List[Dict[str, Any]] = [{"type": "text", "text": f"[Images from {tool_name}]"}]
        for k, im in enumerate(images, 1):
            label = str(im.get("label") or f"image {k}")
            data = im.get("data") or b""
            if isinstance(data, str):
                data = data.encode("latin-1")
            url = f"data:{im.get('mime') or 'image/png'};base64," + base64.b64encode(data).decode("ascii")
            parts.append({"type": "text", "text": f"Image {k}: {label}"})
            parts.append({"type": "image_url", "image_url": {"url": url}, "_label": label,
                          "_tokens": int(im.get("tokens") or 1200)})
        m = {"role": "user", "content": parts}
        self.messages.append(m)
        return m

    def add_page_images(self, header: str, pages: List[Dict[str, Any]]) -> Dict[str, Any]:
        """An attached PDF's pages as ONE user message (pdf_pages_for_message): the header, then per page its label, its
        image and its text (Claude PDF support: each page's text is provided alongside its image)."""
        import base64
        parts: List[Dict[str, Any]] = [{"type": "text", "text": header}]
        for pg in pages:
            url = f"data:{pg.get('mime') or 'image/jpeg'};base64," + base64.b64encode(pg["data"]).decode("ascii")
            parts.append({"type": "text", "text": f"## {pg['label']}"})
            parts.append({"type": "image_url", "image_url": {"url": url}, "_label": pg["label"],
                          "_tokens": int(pg.get("tokens") or 1200), "_attached": True})
            parts.append({"type": "text", "text": pg.get("text") or ""})
        m = {"role": "user", "content": parts}
        self.messages.append(m)
        return m

    def mask_old_images(self, keep_last: int, keep_low: Optional[int] = None) -> int:
        """Keep the newest images; older image parts become a text stub naming the image. Returns tokens saved.
        Batch pruning at a high / low mark (Anthropic computer-use reference, interval pruning): nothing changes while
        there are at most `keep_last` images; past that, the oldest are stubbed down to `keep_low` (default and maximum:
        keep_last), so the stubbed set - and the cached prompt prefix - changes once per batch, not on every new image."""
        # attached PDF pages stay while they are recent (Claude keeps an attached PDF in the conversation); once the
        # chat has moved ATTACHED_KEEP_MESSAGES messages past them their images are pruned like viewed ones and the
        # page text stays (audit 2026-11-07 F03: 100 attached pages were re-sent in every request for the whole chat)
        n_msgs = len(self.messages)
        parts = [(i, j, p) for i, m in enumerate(self.messages) if isinstance(m.get("content"), list)
                 for j, p in enumerate(m["content"]) if _is_image_part(p)]
        # attached pages older than ATTACHED_KEEP_MESSAGES go whatever the marks say; viewed images follow the marks
        old = [(i, j) for i, j, p in parts if p.get("_attached") and n_msgs - i > ATTACHED_KEEP_MESSAGES]
        where = [(i, j) for i, j, p in parts if not p.get("_attached")]
        if keep_last <= 0:
            old += where
        elif len(where) > keep_last:
            target = min(int(keep_low), keep_last) if keep_low and keep_low > 0 else keep_last
            old += where[:-target] if target > 0 else where
        if not old:
            return 0
        old.sort()
        self._invalidate_from(old[0][0])
        saved = 0
        for i, j in old:
            p = self.messages[i]["content"][j]
            stub = image_stub(p)
            saved += max(0, int(p.get("_tokens") or 1200) - estimate_tokens(stub["text"]))
            self.messages[i]["content"][j] = stub
        return saved

    # ---------------- compaction ----------------
    def drop_images(self, note: str) -> int:
        """Replace every image part in the conversation with a text note; returns how many were replaced. Claude Code:
        an image the API refuses is removed and the session continues (CC1-21-25); on an "unprocessable" refusal images
        are removed and the request re-sent (CC1-21-26)."""
        n = 0
        for m in self.messages:
            c = m.get("content")
            if isinstance(c, list) and any(_is_image_part(p) for p in c):
                new = []
                for p in c:
                    if _is_image_part(p):
                        n += 1
                        new.append({"type": "text", "text": note.format(label=p.get("_label") or "image")})
                    else:
                        new.append(p)
                m["content"] = new
        if n:
            self._anchor = None                       # the prefix changed: token counts are estimated again
        return n

    def mask_old_observations(self, keep_last_turns: int, min_gain: int = 0) -> int:
        """Replace older tool outputs with stubs. Returns tokens saved. With min_gain, nothing is changed until the pass
        would free at least that many tokens: masking one result per step moved the first changed message forward on
        every request, so the last turns were never served from the prefix cache."""
        saved = 0
        # find index boundary: keep last `keep_last_turns` tool messages intact
        tool_idx = [i for i, m in enumerate(self.messages) if m.get("role") == "tool"]
        cut = tool_idx[:-keep_last_turns] if keep_last_turns > 0 else tool_idx
        to_mask = [i for i in cut if isinstance(self.messages[i].get("content") or "", str)
                   and self.messages[i].get("name") not in PROTECTED_TOOLS
                   and not (self.messages[i].get("content") or "").startswith("[tool output masked")
                   and estimate_tokens(self.messages[i].get("content") or "") > 60]
        a_idx = [i for i, m in enumerate(self.messages) if m.get("role") == "assistant"]
        if settings().fixes.keep_loop_thinking:   # N: the current turn's thinking stays, only earlier turns' goes
            a_idx = [i for i in a_idx if i < self._last_user_index()] + [len(self.messages)]
        to_strip = [i for i in a_idx[:-1] if "reasoning_content" in self.messages[i]]
        if settings().fixes.keep_prior_thinking:         # 5.x: prior turns' thinking stays (see add_user)
            to_strip = []
        if min_gain > 0:
            gain = sum(estimate_tokens(self.messages[i].get("content") or "") for i in to_mask) +                 sum(estimate_tokens(self.messages[i]["reasoning_content"]) for i in to_strip)
            if gain < min_gain:
                return 0
        if to_mask or to_strip:
            self._invalidate_from(min(to_mask + to_strip))
        for i in to_mask:
            m = self.messages[i]
            c = m.get("content") or ""
            t = estimate_tokens(c)
            head = c.strip().splitlines()[0][:120] if c.strip() else ""
            m["content"] = f"[tool output masked: {m.get('name','tool')}, ~{t} tokens. first line: {head}]"
            saved += t
            self.masked += 1
        # drop stale reasoning_content on old assistant turns
        for i in to_strip:
            saved += estimate_tokens(self.messages[i]["reasoning_content"])
            del self.messages[i]["reasoning_content"]
        return saved

    def clear_old_tool_results(self) -> int:
        """fixes-v1 E (Anthropic context editing, clear_tool_uses: trigger / keep / clear_at_least / exclude_tools):
        replace the oldest tool results with a placeholder, keep the last `clear_keep` tool uses and the tool calls
        themselves (clear_tool_inputs=false). Returns tokens cleared; 0 when less than clear_at_least_tokens would go
        (the strategy is then not applied). The unchanged prefix keeps its cache credit via _invalidate_from."""
        f = settings().fixes
        tool_idx = [i for i, m in enumerate(self.messages) if m.get("role") == "tool"]
        cut = tool_idx[:-f.clear_keep] if f.clear_keep > 0 else tool_idx
        todo = []
        for i in cut:
            m = self.messages[i]
            c = m.get("content")
            if not isinstance(c, str) or c.startswith("[tool result cleared") or m.get("name") in f.clear_exclude_tools \
                    or m.get("name") in PROTECTED_TOOLS:
                continue
            todo.append((i, estimate_tokens(c)))
        gain = sum(t for _, t in todo)
        if not todo or gain < max(1, f.clear_at_least_tokens):
            return 0
        self._invalidate_from(todo[0][0])
        saved = 0
        for i, t in todo:
            m = self.messages[i]
            sp = _SPILL_PATH.search(m.get("content") or "")
            how = CLEARED_SPILL.format(path=sp.group(1)) if sp else CLEARED_RERUN
            ph = CLEARED_FMT.format(name=m.get("name", "tool"), tokens=t, how=how)
            saved += max(0, t - estimate_tokens(ph))
            m["content"] = ph
        self.cleared += len(todo)
        return saved

    def _invalidate_from(self, i: int) -> None:
        """messages[i] is about to change. The prompt prefix before it is unchanged, so vLLM still serves it from the
        prefix cache: keep the server-counted size of that prefix (anchor minus the estimate of messages[i:n]) and
        re-estimate from i on. Call before mutating. A rewrite from the start (summary, drop) uses drop_anchor."""
        if not self.anchored():
            return
        n, real = self._anchor
        if i >= n:
            return
        tail = sum(_msg_tokens(m) for m in self.messages[i:n])      # _msg_tokens counts kept thinking too
        if i <= 0 or real - tail <= 0:
            self._anchor = None
        else:
            self._anchor = (i, real - tail)

    async def summarize(self, llm: VLLMClient, keep_last: int = 6) -> int:
        """Summarise everything but the user's messages and the last `keep_last` messages. One summariser for both
        context paths (summarize_all_users). The older one kept only messages[0] as "the task" (in a chat with several
        requests the current request went into the summary; with attached pages messages[0] is the page images) and cut
        the transcript at 60,000 characters, which dropped the newest work first."""
        return await self.summarize_all_users(llm, keep_last)

    # ---------------- Claude-style auto-compaction (budget.auto_compact) ----------------
    @staticmethod
    def window(llm: Optional[VLLMClient]) -> int:
        """auto_compact_window, else the served max_model_len (vLLM /v1/models), else llm.max_model_len."""
        b = settings().budget
        if b.auto_compact_window:
            return int(b.auto_compact_window)
        if llm is not None:
            try:
                return int(llm.context_window())
            except Exception:
                pass
        return int(settings().llm.max_model_len)

    @staticmethod
    def _render(m: Dict[str, Any]) -> str:
        """One message as transcript text for the summariser, uncut (tool results are already capped by cap_output)."""
        role = m.get("role")
        c = m.get("content")
        if isinstance(c, list):
            c = " ".join(p.get("text", "") if p.get("type") == "text" else f"[image: {p.get('_label') or 'image'}]"
                         for p in c if isinstance(p, dict))
        c = str(c or "")
        if m.get("tool_calls"):
            c += " " + " ".join(f"[call {tc.get('function', {}).get('name')}({tc.get('function', {}).get('arguments')})]"
                                for tc in m["tool_calls"])
        if role == "tool":
            return f"tool result ({m.get('name', 'tool')}): {c}"
        return f"{role}: {c}"

    @staticmethod
    def _chunks(lines: List[str], budget: int) -> List[str]:
        """Split the transcript into pieces of at most ~budget tokens; a longer single message is split too, so every
        part reaches the summariser (nothing is cut unseen)."""
        out: List[str] = []
        cur: List[str] = []
        acc = 0
        for line in lines:
            t = estimate_tokens(line)
            if t > budget:
                step = max(1000, int(len(line) * budget / max(1, t)))
                pieces = [line[i:i + step] for i in range(0, len(line), step)]
            else:
                pieces = [line]
            for p in pieces:
                pt = estimate_tokens(p)
                if cur and acc + pt > budget:
                    out.append("\n".join(cur))
                    cur, acc = [], 0
                cur.append(p)
                acc += pt
        if cur:
            out.append("\n".join(cur))
        return out

    async def summarize_all_users(self, llm: VLLMClient, keep_last: int = 6) -> int:
        """Claude Code compaction ("the summary keeps your requests"): every user message stays verbatim, the last
        `keep_last` messages stay, and everything else is summarised in chunks (each chunk refines the summary so
        far). Returns tokens freed (estimate); 0 when there is nothing to summarise."""
        start = self._tail_start(keep_last)
        # the kept tail never starts with a tool result (or the images of one) without the call that produced it
        while start > 0 and (self.messages[start].get("role") == "tool" or isinstance(self.messages[start].get("content"), list)):
            start -= 1
        older, tail = self.messages[:start], self.messages[start:]
        users = [m for m in older if m.get("role") == "user" and isinstance(m.get("content"), str)]
        middle = [m for m in older if not (m.get("role") == "user" and isinstance(m.get("content"), str))]
        if not middle:
            return 0
        before = self.estimated_tokens()
        budget = max(4000, min(self.window(llm) // 4, 100_000))
        parts = self._chunks([self._render(m) for m in middle], budget)
        summary = ""
        for k, part in enumerate(parts, 1):
            text = (f"Summary so far:\n{summary}\n\n" if summary else "") + \
                   f"Conversation part {k} of {len(parts)} (the user's messages are kept separately, verbatim):\n{part}"
            res = await llm.chat([{"role": "system", "content": prompts.SUMMARIZER_AUTO_SYSTEM},
                                  {"role": "user", "content": text}],
                                 enable_thinking=False, max_tokens=AUTO_SUMMARY_TOKENS, reasoning_effort="low")
            summary = res.content.strip() or summary
        summary = summary or "(summary unavailable)"
        note = (SUMMARY_PREFIX + "\n(The user's messages above are kept verbatim; this summary covers the work done "
                "since the conversation began, in order.)\n" + summary)
        self.messages = users + [{"role": "system", "content": note}] + tail
        self.drop_anchor()
        self.compactions += 1
        return before - self.estimated_tokens()

    def _auto_clear(self, info: Dict[str, Any], before: int) -> int:
        """Tool-result clearing in auto-compact mode (Anthropic context editing: trigger 100K input tokens, keep the last
        3 tool results, clear_at_least per pass). Runs before the ~967K compaction, so a long document task does not carry
        every old tool result; the compaction guard then measures what is left. Returns the context size after clearing."""
        trig = int(getattr(settings().budget, "clear_tool_results_after_tokens", 0) or 0)
        if not (settings().fixes.clear_tool_results and trig > 0 and before >= trig):
            return before
        freed = self.clear_old_tool_results()
        if freed:
            info["cleared"] = freed
            info["tokens_before_clear"] = before
            before = self.total_tokens()
            info["tokens_before"] = before
        return before

    def _clear_warning(self, info: Dict[str, Any], tokens: int) -> None:
        """O (BUILD-08-15): near the clearing point the model is told once, so it can save what it still needs to files
        before older tool results go. Re-armed by every clear, so each clear gets one warning ahead of it."""
        f = settings().fixes
        trig = int(getattr(settings().budget, "clear_tool_results_after_tokens", 0) or 0)
        if not (f.clear_warning and f.clear_tool_results and trig > 0):
            return
        if info.get("cleared"):
            self._clear_warned = False
        elif not self._clear_warned and tokens >= f.clear_warning_frac * trig:
            self._clear_warned = True
            info["clear_warning"] = True

    async def _enforce_auto(self, llm: Optional[VLLMClient], info: Dict[str, Any]) -> Dict[str, Any]:
        """Claude Code auto-compaction: nothing is masked or summarised until the context reaches the window minus an
        output reserve (CLAUDE_CODE_AUTO_COMPACT_WINDOW; 1M models compact "at about 967K"). Thrash guard: THRASH_ROW
        compactions in a row that free under THRASH_MIN_FRAC of the window raise CompactionThrashing."""
        b = settings().budget
        win = self.window(llm)
        trigger = max(win // 2, win - int(b.auto_compact_reserve_tokens))
        info["trigger"] = trigger
        before = self._auto_clear(info, info["tokens_before"])
        self._clear_warning(info, before)
        if before >= trigger and llm is not None:
            n = self.compactions
            try:
                await self.summarize_all_users(llm, b.keep_last_turns_unmasked)
                info["summarized"] = self.compactions > n
            except Exception as e:
                info["summary_error"] = str(e)
                self.mask_old_observations(2)          # emergency, as on the older path
            freed = before - self.total_tokens()
            info["freed"] = freed
            self._thrash = self._thrash + 1 if freed < THRASH_MIN_FRAC * win else 0
            if self._thrash >= THRASH_ROW:
                raise CompactionThrashing(
                    f"auto-compaction freed less than {int(THRASH_MIN_FRAC * 100)}% of the {win}-token window "
                    f"{THRASH_ROW} times in a row (context ~{self.total_tokens()} tokens); stopped instead of compacting "
                    "again. Start a new chat, or split the request into smaller parts.")
        info["tokens_after"] = self.total_tokens()
        return info

    def minimal(self) -> None:
        """Last-resort context (Terminus 2 'ultimate fallback'): the user's messages + the latest summary + the last
        assistant/tool pair. Every typed user message stays (messages[0] alone is not "the task": in a chat with several
        requests the current one sat in the dropped middle, and with attached pages messages[0] is the page images)."""
        users = [m for m in self.messages if m.get("role") == "user" and isinstance(m.get("content"), str)]
        head = users or self.messages[:1]
        summ = [m for m in self.messages[1:] if str(m.get("content", "")).startswith("[Conversation summary")][-1:]
        start = max(1, self._tail_start(2)) if len(self.messages) > 3 else 1
        # the tail never starts with a tool result (or the images of one) without its call: walk back to the call that
        # made them, as the auto path does; parallel calls leave several results (audit 2026-11-07 F14)
        while start > 1 and (self.messages[start].get("role") == "tool" or isinstance(self.messages[start].get("content"), list)):
            start -= 1
        keep = {id(m) for m in head + summ}
        tail = [m for m in self.messages[start:] if id(m) not in keep]
        self.messages = head + summ + tail
        self.drop_anchor()
        self.mask_old_observations(1)

    async def enforce(self, llm: Optional[VLLMClient]) -> Dict[str, Any]:
        b = settings().budget
        info = {"tokens_before": self.total_tokens(), "masked": 0, "summarized": False}
        if b.auto_compact:                      # Claude-style: no masking / early summary / hard drop
            return await self._enforce_auto(llm, info)
        if info["tokens_before"] > b.mask_observations_after_tokens:
            info["masked"] = self.mask_old_observations(b.keep_last_turns_unmasked,
                                                        min_gain=b.mask_observations_after_tokens // 20)
        if self.total_tokens() > b.summarize_after_tokens and settings().fixes.clear_tool_results:
            # fixes-v1 E: only when the summarize trigger fires, clear the oldest tool results first and summarize
            # only if the context is still over the trigger (never on every step)
            info["cleared"] = self.clear_old_tool_results()
        if self.total_tokens() > b.summarize_after_tokens and llm is not None:
            try:
                await self.summarize(llm)
                info["summarized"] = True
            except Exception as e:
                info["summary_error"] = str(e)
                # emergency: mask everything
                self.mask_old_observations(2)
        # hard limit: drop oldest non-task messages until under the cliff. A conversation summary and the user's own
        # messages are kept (Claude Code compaction keeps the user's requests; audit 2026-11-07 F14: the loop deleted
        # the summary it had just made), so the cut starts after them.
        while self.total_tokens() > b.hard_context_limit_tokens and len(self.messages) > 3:
            i = 1
            while i < len(self.messages) - 2 and (
                    str(self.messages[i].get("content", "")).startswith("[Conversation summary")
                    or (self.messages[i].get("role") == "user" and isinstance(self.messages[i].get("content"), str))):
                i += 1
            if i >= len(self.messages) - 2:
                break
            # an assistant turn, its tool results and the images they attached go together. A step whose results reach
            # into the protected last two messages is not cut: deleting the call and only some of its results left a
            # tool result without its call, which the server rejects.
            j = i + 1
            while j < len(self.messages) and (self.messages[j].get("role") == "tool"
                                              or isinstance(self.messages[j].get("content"), list)):
                j += 1
            if j > len(self.messages) - 2 and j > i + 1:
                break
            del self.messages[i:j]
            self.drop_anchor()
        info["tokens_after"] = self.total_tokens()
        return info
