from __future__ import annotations

import asyncio
import difflib
import inspect
import json
import logging
import os
import re
import traceback
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath
from typing import Any, Awaitable, Callable, Dict, List, Optional, Tuple

CLOSE_NAME = 0.85      # difflib ratio: kvbfederal.pdf vs kvbfedral.pdf = 0.98; 0f9502_x.pdf vs 738d4f_x.pdf = 0.73
TRACE_KEY = "tool_traceback"       # ToolContext.extra key a failed tool call leaves its full traceback under (trajectory only)
INVALID_JSON_EXCERPT = 500
# Claude Code accepts these argument names for the parameter a tool really has (LOG-01-206: file_path / path /
# file_text / file_content aliases); applied only when the tool has the target and not the alias
# Claude Code / Anthropic tool parameter names -> ours. "command" (Anthropic bash tool, TOOLS-16-08) for bash's "cmd":
# Qwen3.8-Flash-Next sent "command" 7 times in two chats on 2026-11-02, each a failed call; old_string / new_string are
# Claude Code's Edit names.
ARG_ALIASES = (("file_path", "path"), ("file_text", "content"), ("file_content", "content"), ("command", "cmd"),
               ("old_string", "old"), ("new_string", "new"))
log = logging.getLogger("harness.tools")


@dataclass
class ToolContext:
    sandbox: Any                       # harness.sandbox.Sandbox
    workdir: str
    session_id: str
    skills: Any = None                 # harness.skills.SkillRegistry
    events: Any = None                 # harness.events.EventBus
    llm: Any = None                    # VLLMClient (for view_pages VLM calls)
    approvals: Any = None              # harness.approvals.ApprovalGate
    extra: Dict[str, Any] = field(default_factory=dict)


@dataclass
class Tool:
    name: str
    description: str
    parameters: Dict[str, Any]
    run: Callable[..., Awaitable[str]]
    requires_approval: bool = False
    read_only: bool = False
    schema_fn: Optional[Callable[[], Dict[str, Any]]] = None     # flag-dependent {"description", "parameters"} override
    available: Optional[Callable[[], bool]] = None                # False: not offered to the model (e.g. no browser set up)

    def schema(self) -> Dict[str, Any]:
        d, p = self.description, self.parameters
        if self.schema_fn is not None:
            o = self.schema_fn()
            d, p = o.get("description", d), o.get("parameters", p)
        return {"type": "function", "function": {"name": self.name, "description": d, "parameters": p}}


class ToolRegistry:
    def __init__(self):
        self._tools: Dict[str, Tool] = {}

    def register(self, tool: Tool) -> Tool:
        self._tools[tool.name] = tool
        return tool

    def get(self, name: str) -> Optional[Tool]:
        return self._tools.get(name)

    def names(self) -> List[str]:
        return list(self._tools)

    def schemas(self, allow: Optional[List[str]] = None) -> List[Dict[str, Any]]:
        return [t.schema() for n, t in self._tools.items()
                if (allow is None or n in allow) and (t.available is None or t.available())]

    def subset(self, names: List[str]) -> "ToolRegistry":
        r = ToolRegistry()
        for n in names:
            if n in self._tools:
                r.register(self._tools[n])
        return r

    def precheck(self, name: str, args: Dict[str, Any]) -> Tuple[Dict[str, Any], Optional[str]]:
        """The argument checks of call() without running the tool: (arguments with aliases renamed, None) or
        (args, error text). The orchestrator runs this before asking the user, so a call that would fail on its
        arguments is never put to the user for approval (2026-11-02 logs: approvals for bash without cmd and edit
        without path, each followed by a bad-arguments error)."""
        t = self.get(name)
        if t is None or not isinstance(args, dict) or invalid_json_args(args):
            return args, None                    # call() reports these itself
        try:
            schema = t.schema()["function"]["parameters"]
        except Exception:
            schema = t.parameters
        return check_args(name, schema, args)

    async def call(self, name: str, ctx: ToolContext, args: Dict[str, Any]) -> str:
        t = self.get(name)
        if t is None or (t.available is not None and not t.available()):
            return f"[error] unknown tool: {name}. Available: {', '.join(self.names())}"
        if not isinstance(args, dict):
            args = {}
        if invalid_json_args(args):
            return invalid_json_result(name, args)
        try:
            schema = t.schema()["function"]["parameters"]
        except Exception:
            schema = t.parameters
        args, err = check_args(name, schema, args)
        if err:
            return err
        try:
            sig = inspect.signature(t.run)
            if any(p.kind is p.VAR_KEYWORD for p in sig.parameters.values()):
                # a tool with **flags takes argument names that are not Python names (grep "-i", "-A", "-C")
                kwargs = {k: v for k, v in args.items() if k != "ctx"}
            else:
                kwargs = {k: v for k, v in args.items() if k in sig.parameters and k != "ctx"}
            try:
                sig.bind(ctx, **kwargs)
            except TypeError as e:
                return bad_arguments(name, schema, str(e), sig, kwargs)
            out = t.run(ctx, **kwargs)
            if inspect.isawaitable(out):
                out = await out
            return cap_output(ctx, name, out if isinstance(out, str) else str(out))
        except Exception as e:  # tools never crash the loop
            # the model gets the one-line error; the full traceback goes to the trajectory (TOOLS-14-17: the Python SDK
            # logs the exception with its stack trace)
            tb = traceback.format_exc()
            log.error("tool %s failed\n%s", name, tb)
            try:
                ctx.extra[TRACE_KEY] = tb
            except Exception:
                pass
            return f"[error] {name} failed: {type(e).__name__}: {e}"


# ------------------------------------------------------------------ argument checks (TOOLS-12-09..11, GH1-20-94/97, LOG-01-443/206)
def invalid_json_args(args: Dict[str, Any]) -> bool:
    """llm._parse_tool_args gives {"_raw": <text>} for arguments it could not parse as a JSON object."""
    return list(args) == ["_raw"] and isinstance(args["_raw"], str)


def invalid_json_result(name: str, args: Dict[str, Any]) -> str:
    """The tool is not run. The error carries {"INVALID_JSON": "<raw>"} built with a JSON library, so quotes in the raw
    text are escaped (Anthropic fine-grained tool streaming: wrap the invalid input under one key and return it as an
    error result so the model can retry)."""
    raw = args["_raw"]
    excerpt = raw[:INVALID_JSON_EXCERPT] + (" ..." if len(raw) > INVALID_JSON_EXCERPT else "")
    return (f"[error] INVALID_JSON: the arguments for {name} are not valid JSON, so the tool was not run. "
            "Send the call again with one valid JSON object. " + json.dumps({"INVALID_JSON": excerpt}, ensure_ascii=False))


def _describe(spec: Any) -> str:
    return str(spec.get("type")) if isinstance(spec, dict) and isinstance(spec.get("type"), str) else "any"


def _params_line(schema: Dict[str, Any]) -> str:
    props = schema.get("properties") or {}
    req = [r for r in (schema.get("required") or []) if isinstance(r, str)]
    line = "Required: " + (", ".join(f"{r} ({_describe(props.get(r))})" for r in req) if req else "none") + "."
    opt = [k for k in props if k not in req]
    return line + (" Optional: " + ", ".join(opt) + "." if opt else "")


def bad_arguments(name: str, schema: Dict[str, Any], detail: str, sig=None, given: Optional[Dict[str, Any]] = None) -> str:
    """A bad-arguments error that names the parameter and lists the required ones (TOOLS-04-18), not a Python TypeError.
    `detail` is already readable, or a TypeError text when `sig` is given (the missing parameters come from the signature)."""
    if sig is not None:
        missing = [p.name for p in list(sig.parameters.values())[1:] if p.default is p.empty
                   and p.kind in (p.POSITIONAL_OR_KEYWORD, p.KEYWORD_ONLY) and p.name not in (given or {})]
        detail = ("missing required parameter " + ", ".join(f"'{m}'" for m in missing)) if missing else detail
    return f"[error] bad arguments for {name}: {detail}. {_params_line(schema)} Call it again with corrected arguments."


def _coerce(value: Any, spec: Any):
    """(value, ok): a JSON-encoded string for an array / object, a padded string number and the like are converted to the
    schema's type (Claude Code: numbers and arrays sent as strings by open models are parsed; LOG-01-443, LOG-01-206)."""
    t = spec.get("type") if isinstance(spec, dict) else None
    if not isinstance(t, str):
        return value, True
    if t == "integer":
        if isinstance(value, bool):
            return value, False
        if isinstance(value, int):
            return value, True
        try:
            f = float(value.strip()) if isinstance(value, str) else (value if isinstance(value, float) else None)
        except ValueError:
            return value, False
        return (int(f), True) if f is not None and f.is_integer() else (value, False)
    if t == "number":
        if isinstance(value, bool):
            return value, False
        if isinstance(value, (int, float)):
            return value, True
        try:
            return (float(value.strip()), True) if isinstance(value, str) else (value, False)
        except ValueError:
            return value, False
    if t == "boolean":
        if isinstance(value, bool):
            return value, True
        if isinstance(value, str) and value.strip().lower() in ("true", "false"):
            return value.strip().lower() == "true", True
        return value, False
    if t == "string":
        if isinstance(value, str):
            return value, True
        if isinstance(value, bool):
            return value, False
        if isinstance(value, (int, float)):          # a number for a string parameter is made a string
            return str(value), True
        # a list of whole numbers is a page list ([1, 3] for read's pages, which its own error text suggests): "1,3"
        if isinstance(value, list) and value and all(isinstance(v, int) and not isinstance(v, bool) for v in value):
            return ",".join(str(v) for v in value), True
        return value, False                          # any other list, or an object: the tool would fail on it
    if t in ("array", "object"):
        want = list if t == "array" else dict
        if isinstance(value, str) and value.strip()[:1] == ("[" if t == "array" else "{"):
            try:
                value = json.loads(value)
            except ValueError:
                return value, False
        if not isinstance(value, want):
            return value, False
        items = spec.get("items") if t == "array" else None
        if isinstance(items, dict) and items.get("type") in ("integer", "number"):
            fixed = [_coerce(v, items) for v in value]
            if not all(ok for _, ok in fixed):
                return value, False
            value = [v for v, _ in fixed]
        return value, True
    return value, True


def check_args(name: str, schema: Dict[str, Any], args: Dict[str, Any]):
    """Check the parsed arguments against the tool's JSON schema before the tool runs (GH1-20-94; Claude Code validates
    tool input against the schema and returns the error to the model): known aliases renamed, simple type coercion, missing
    required parameters and wrong types named. Returns (arguments, None) or (args, error text). Parameters the schema does
    not list are left alone (stray parameters are ignored, as in Claude Code)."""
    props = schema.get("properties") if isinstance(schema, dict) else None
    if not isinstance(props, dict) or not props:
        return args, None
    out = {k: v for k, v in args.items() if v is not None}      # null = not given, so the tool's default applies
    for alias, target in ARG_ALIASES:
        if alias in out and alias not in props and target in props and out.get(target) is None:
            out[target] = out.pop(alias)
    for k, v in list(out.items()):
        if k not in props:
            continue
        fixed, ok = _coerce(v, props[k])
        if not ok:
            shown = json.dumps(v, ensure_ascii=False, default=str)
            return args, bad_arguments(name, schema, f"parameter '{k}' must be {_describe(props[k])}, got "
                                                     f"{type(v).__name__} {shown[:60]}{'...' if len(shown) > 60 else ''}")
        out[k] = fixed
    missing = [r for r in (schema.get("required") or []) if isinstance(r, str) and out.get(r) is None]
    if missing:
        return args, bad_arguments(name, schema, "missing required parameter " + ", ".join(f"'{m}'" for m in missing))
    return out, None


def spill_root() -> Path:
    from ..config import settings
    return (Path(settings().paths.data_dir) / "spill").resolve()


_SUB_ID = r"-sub[A-Za-z_]{0,3}\d+"                   # subagents.py: "<parent id>-sub<kind[:3]><n>"


def own_spill(ctx: ToolContext, hp: Path) -> bool:
    """True when hp is in a spill folder of this chat: its own (cap_output, hook output and bash job files are saved
    under spill/<session id>), its parent's when it is a subagent, or one of its own subagents'."""
    try:
        parts = hp.relative_to(spill_root()).parts
    except ValueError:
        return False
    if not parts:
        return False
    name, sid = os.path.normcase(parts[0]), os.path.normcase(str(ctx.session_id))
    m = re.fullmatch("(.+)" + _SUB_ID, sid)
    return (name == sid or (m is not None and name == m.group(1))
            or re.fullmatch(re.escape(sid) + _SUB_ID, name) is not None)


def tool_path(ctx: ToolContext, path: str) -> Path:
    """sandbox.host_path for a tool that reads, with /spill limited to this chat's folders: the spill root is shared by
    every chat on the machine, and one chat must not read another's saved outputs."""
    hp = ctx.sandbox.host_path(path)
    try:
        spill = Path(hp).is_relative_to(spill_root())
    except Exception:
        spill = False
    if spill and not own_spill(ctx, Path(hp)):
        raise PermissionError(f"{path} is not one of this chat's saved outputs. Each chat can open only its own files, "
                              f"which are under /spill/{ctx.session_id}/")
    return hp


def existing_path(ctx: ToolContext, path: str) -> Tuple[Optional[Path], str]:
    """Host path of an existing file for a read-only tool, and a note for the model ("" when the path exists).
    Models retype unusual names from memory ("kvbfederal.pdf" for "kvbfedral.pdf") and repeat the same name after a
    "did you mean" hint, so the one close name in that folder is opened, with a note naming it (shell-style
    autocorrect: git help.autocorrect, zsh CORRECT). No close name, or several: an error listing the folder."""
    p = tool_path(ctx, path)
    if p.exists():
        return p, ""
    folder = PurePosixPath(path).parent
    names = sorted(x.name for x in p.parent.iterdir()) if p.parent.is_dir() else []
    digits = re.findall(r"\d+", p.name)              # report_v2.pdf never opens report_v1.pdf
    close = [n for n in difflib.get_close_matches(p.name, names, n=3, cutoff=CLOSE_NAME) if re.findall(r"\d+", n) == digits]
    if len(close) == 1:
        # the corrected name goes through the same resolve + containment check as a typed path: a link or junction
        # with a near-miss name must not open a file outside the workspace
        typed = str(path).rstrip("/\\")
        cut = max(typed.rfind("/"), typed.rfind("\\")) + 1
        try:
            found = tool_path(ctx, typed[:cut] + close[0])
        except (PermissionError, ValueError, OSError):
            found = None
        if found is not None and found.exists():
            return found, (f"[note] {path} does not exist; opened {folder / close[0]} (the only close name). "
                           "Copy that exact path next time.\n")
    shown = ", ".join(names[:40]) + (" ..." if len(names) > 40 else "") if names else "(this folder does not exist)"
    return None, f"[error] not found: {path}. Files in {folder}: {shown}"


def _take_lines(lines: List[str], budget: int, from_end: bool = False) -> List[str]:
    from ..llm import estimate_tokens
    out: List[str] = []
    acc = 0
    for line in (reversed(lines) if from_end else lines):
        t = estimate_tokens(line) + 1
        if acc + t > budget:
            if not out:                          # one huge line: keep a slice of it (<= 1 token per char)
                out.append(line[-budget:] if from_end else line[:budget])
            break
        out.append(line)
        acc += t
    return list(reversed(out)) if from_end else out


def cap_output(ctx: ToolContext, name: str, out: str) -> str:
    """One cap for every tool result (Codex tool_output_token_limit / Claude Code saved-output pattern).
    Over budget.tool_output_max_tokens the full text is saved to <data_dir>/spill/<session>/<n>-<tool>.txt
    and the model gets head + tail + the /spill path to page through with read or grep."""
    from ..config import settings
    from ..llm import estimate_tokens
    cap = settings().budget.tool_output_max_tokens
    if name in ("read", "view_pages"):       # they page themselves (Claude Read: up to 25K tokens per call)
        cap = max(cap, settings().budget.read_tool_max_tokens)
    total = estimate_tokens(out)
    if cap <= 0 or total <= cap:
        return out
    n = ctx.extra["spill_n"] = ctx.extra.get("spill_n", 0) + 1
    rel = f"{ctx.session_id}/{n:03d}-{name}.txt"
    try:
        p = Path(settings().paths.data_dir) / "spill" / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(out, encoding="utf-8")
        where = f"saved to /spill/{rel}; page through it with read(path='/spill/{rel}', offset=..., limit=...) " \
                f"or grep(pattern=..., path='/spill/{ctx.session_id}', output_mode='content')"
    except Exception as e:
        where = f"could not be saved ({type(e).__name__}); re-run with a narrower command"
    lines = out.splitlines()
    head = _take_lines(lines, cap // 2)
    rest = lines[len(head):]
    cut = bool(head) and len(head[-1]) < len(lines[len(head) - 1])   # the head ends inside a line too long to show whole
    if cut:                                                  # what is left of that line can still be the tail
        rest = [lines[len(head) - 1][len(head[-1]):]] + rest
    tail_budget = cap // 2 - 200
    tail = _take_lines(rest, tail_budget, from_end=True) if tail_budget > 0 else []
    cut = cut or (len(tail) == 1 and len(tail[0]) < len(rest[-1]))
    if cut:
        # a very long line (minified JSON, a one-line error): its end is kept too, and the cut is stated in characters
        nh, nt = len("\n".join(head)), len("\n".join(tail))
        note = (f"[output capped: {len(lines)} line{'s' if len(lines) != 1 else ''}, {len(out)} characters, ~{total} "
                f"tokens; a line too long to show whole was cut: showing the first {nh} and last {nt} characters, "
                f"about {max(0, len(out) - nh - nt)} characters omitted. Full output {where}]")
    else:
        omitted = len(lines) - len(head) - len(tail)
        note = (f"[output capped: {len(lines)} lines, ~{total} tokens; showing the first {len(head)} and last {len(tail)} "
                f"lines, {omitted} lines omitted. Full output {where}]")
    if settings().fixes.spill_steering:                      # fixes-v1 D
        from ..fixes import STEERING_NOTE
        note = note[:-1] + " " + STEERING_NOTE + "]"
    return "\n".join(head) + f"\n...\n{note}\n...\n" + "\n".join(tail)


default_registry = ToolRegistry()


def tool(name: str, description: str, parameters: Dict[str, Any], **flags):
    def deco(fn):
        default_registry.register(Tool(name, description, parameters, fn, **flags))
        return fn
    return deco
