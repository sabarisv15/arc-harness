"""load_skill — Agent Skills progressive disclosure: the catalog (name + description) is in the system prompt; the full
SKILL.md loads on demand. Follows the agentskills.io client guide: the name is an enum of real skills, the body comes
without frontmatter inside <skill_content> with the skill folder and its resource files listed (not read up front),
repeat loads are skipped, and loaded content is protected from context masking (context.PROTECTED_TOOLS).
"""
from __future__ import annotations

from .base import tool, ToolContext
from .. import skills as _skills

# "first tool call ... before you read the file": Claude.ai Opus 4.8 prompt (SKILL.md is read before the upload)
_DESC = ("Load the full instructions of one listed skill: its steps, gotchas and checks, plus its scripts copied to "
         "/work/.skills/<name>/. Call it once, as your first tool call, before you read the file or run code, when "
         "the task reads, analyses, creates or edits a kind of file a skill covers (for example the tables in a PDF, "
         "a spreadsheet's numbers, or a Word, PowerPoint or PDF file to make), or needs a chart or Tamil answers. "
         "Do not load a skill you do not need; each one adds to your context.")
_PARAMS = {"type": "object", "properties": {"name": {"type": "string", "description": "skill name from the list"}},
           "required": ["name"]}


def _schema():
    if not _skills.LOADED_NAMES:
        return {}
    p = {"type": "object", "properties": {"name": {"type": "string", "enum": list(_skills.LOADED_NAMES),
                                                   "description": "skill name from the list"}}, "required": ["name"]}
    return {"description": _DESC, "parameters": p}


@tool("load_skill", _DESC, _PARAMS, read_only=True, schema_fn=_schema)
async def load_skill(ctx: ToolContext, name: str) -> str:
    if ctx.skills is None:
        return "[error] no skills registry"
    sk = ctx.skills.get(name)
    if sk is None:
        return f"[error] unknown skill '{name}'. Available: {', '.join(ctx.skills.names())}"
    if name in ctx.extra.setdefault("skills_loaded", set()):
        return (f"[skill {name} is already loaded in this chat; its instructions are above and its scripts are in "
                f"/work/.skills/{name}/]")
    return load_into(ctx, name)


def load_into(ctx: ToolContext, name: str) -> str:
    """Mark the skill (and its dependencies) loaded, copy its files to /work/.skills/ and return the text;
    "" when it is unknown or already loaded. Used by load_skill and by path-scoped loading in the orchestrator."""
    sk = ctx.skills.get(name) if ctx.skills is not None else None
    loaded = ctx.extra.setdefault("skills_loaded", set())
    if sk is None or name in loaded:
        return ""
    loaded.add(name)
    parts = [_one(ctx, name, sk)]
    # skills named in metadata.arcnave-depends come along (once each)
    todo = list(sk.depends)
    while todo:
        dn = todo.pop(0)
        dep = ctx.skills.get(dn)
        if dep is None or dn in loaded:
            continue
        loaded.add(dn)
        parts.append(_one(ctx, dn, dep, needed_by=name))
        todo.extend(dep.depends)
    return "\n\n".join(parts)


def _one(ctx: ToolContext, name: str, sk, needed_by: str = "") -> str:
    native = getattr(ctx.sandbox, "backend", "") == "native"
    ctx.skills.materialize(name, ctx.sandbox.workdir, ctx.sandbox.skills_root() if native else None)
    res = _skills.resource_list(sk.path)
    attrs = f' name="{name}"' + (f' needed_by="{needed_by}"' if needed_by else "")
    # agentskills.io client guide: give the skill's folder so its relative paths resolve (Anthropic's skills say
    # `python scripts/office/soffice.py ...` and "read forms.md", relative to the folder)
    tail = (f"\nSkill folder: /work/.skills/{name}/ (relative paths in these instructions, such as scripts/..., are "
            f"inside it)" + (f"\nResources (run scripts with bash; read the other files when needed): "
                             f"{', '.join(res)}" if res else ""))
    if (sk.path / "LICENSE.txt").exists():
        # 2026-11-12: Anthropic's skills are kept word for word and name claude.ai / Claude Code tools; this line maps
        # them to ours instead of editing the skill text
        tail += ("\nTool names in this skill are Claude's; here use: the view tool or Read tool -> read (images and "
                 "PDF pages too) or view_pages; Bash -> bash; subagents -> run_subagent; present_files -> name the "
                 "deliverables in the final answer's \"Files:\" line.")
    text = f"<skill_content{attrs}>\n{sk.body().strip()}\n{tail}\n</skill_content>"
    return native_paths(ctx.sandbox, text) if native else text


def native_paths(sandbox, text: str) -> str:
    """ARCNAVE-DESKTOP, native backend: Git Bash has no /work. Skill paths become the real copy folder, and /work/<file>
    becomes <file>, relative to the user's folder (the current directory of every command; the file tools take
    relative paths too). Claude Code's skills give real paths the same way."""
    sk = sandbox.bash_path(str(sandbox.skills_root())).rstrip("/")
    if getattr(sandbox, "scratch", None) is not None:      # /work/rows is in the scratch folder (sandbox.host_path)
        text = text.replace("/work/rows", sandbox.bash_path(str(sandbox.scratch)).rstrip("/") + "/rows")
    return text.replace("/work/.skills/", sk + "/").replace("/work/", "")
