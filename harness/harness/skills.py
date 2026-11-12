"""Skill registry — Perplexity/Anthropic Agent Skills format.

skills/<name>/SKILL.md  (frontmatter: name, description[, compatibility, paths, metadata: {arcnave-depends}]) + body
skills/<name>/scripts/  (optional, copied into /work/.skills/<name>/scripts)
skills/<name>/references/ (optional)

Index line per skill (~100 tokens) goes into the system prompt; body (<5K
tokens recommended) loads on demand via load_skill.
"""
from __future__ import annotations

import re
import shutil
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional

from .config import settings

_FM = re.compile(r"^---\s*\n(.*?)\n---\s*\n", re.S)


@dataclass
class Skill:
    name: str
    description: str
    path: Path
    depends: List[str] = field(default_factory=list)
    scripts: List[str] = field(default_factory=list)
    references: List[str] = field(default_factory=list)
    paths: List[str] = field(default_factory=list)       # Claude Code `paths`: globs relative to /work

    def body(self) -> str:
        text = (self.path / "SKILL.md").read_text(encoding="utf-8-sig")     # a BOM hid the frontmatter from _FM
        m = _FM.match(text)
        return text[m.end():] if m else text


def _glob_re(pattern: str) -> "re.Pattern[str]":
    """A `paths` glob as a regex: `**/` any folders (or none), `*` and `?` stay inside one folder."""
    out, i = "", 0
    while i < len(pattern):
        if pattern.startswith("**/", i):
            out, i = out + "(?:.*/)?", i + 3
        elif pattern.startswith("**", i):
            out, i = out + ".*", i + 2
        elif pattern[i] == "*":
            out, i = out + "[^/]*", i + 1
        elif pattern[i] == "?":
            out, i = out + "[^/]", i + 1
        else:
            out, i = out + re.escape(pattern[i]), i + 1
    return re.compile(out + r"\Z")


def _flat(v) -> str:
    """A frontmatter value as the one-line string the registry reads (a YAML list becomes "a, b")."""
    if isinstance(v, (list, tuple)):
        return ", ".join(str(x).strip() for x in v if str(x).strip())
    return "" if v is None else " ".join(str(v).split())


def _parse_frontmatter(text: str) -> Dict[str, str]:
    """The frontmatter as flat strings; the spec's `metadata:` map is stored as "metadata.<key>". Parsed as YAML when
    PyYAML is installed, so a folded description (`description: >`), a `paths:` list and quoted values read as written;
    the line parser below read `>` as the description and an indented list as nothing, so such a skill showed no
    description or never loaded for its paths. Without PyYAML, or on YAML it rejects, the line parser is used."""
    text = text.lstrip("\ufeff")
    m = _FM.match(text)
    fm: Dict[str, str] = {}
    if not m:
        return fm
    try:
        import yaml  # type: ignore
        data = yaml.safe_load(m.group(1))
    except Exception:
        data = None
    if isinstance(data, dict):
        for k, v in data.items():
            if isinstance(v, dict):
                fm[str(k)] = ""
                for k2, v2 in v.items():
                    fm[f"{k}.{k2}"] = _flat(v2)
            else:
                fm[str(k)] = _flat(v)
        return fm
    parent = ""
    for line in m.group(1).splitlines():
        if ":" not in line:
            continue
        k, v = line.split(":", 1)
        v = v.strip().strip('"').strip("'")
        if line[:1] in (" ", "\t") and parent:
            fm[f"{parent}.{k.strip()}"] = v
            continue
        parent = k.strip() if not v else ""
        fm[k.strip()] = v
    return fm


# ArcNave's upload globs for a verbatim skill (Claude Code `paths` syntax, comma-separated); never copied to the sandbox
PATHS_FILE = ".arcnave-paths"
_SKIP = {PATHS_FILE, "__pycache__"}


def resource_list(skill_dir: Path, limit: int = 40) -> List[str]:
    """The files in a skill folder other than SKILL.md, relative and with forward slashes (agentskills.io: SKILL.md
    points at any file in its folder, which the agent reads or runs when needed). Past `limit` files, each top-level
    folder is shown as one `folder/ (N files)` entry (fonts, XML schemas)."""
    files = sorted(p.relative_to(skill_dir).as_posix() for p in skill_dir.rglob("*")
                   if p.is_file() and p.name != "SKILL.md" and not (_SKIP & set(p.relative_to(skill_dir).parts)))
    if len(files) <= limit:
        return files
    out: Dict[str, int] = {}
    for f in files:
        top = f.split("/", 1)[0] + ("/" if "/" in f else "")
        out[top] = out.get(top, 0) + 1
    return [f"{k} ({n} files)" if k.endswith("/") else k for k, n in out.items()]


# names of the last loaded registry, for load_skill's enum (the tool schema has no registry of its own)
LOADED_NAMES: List[str] = []


class SkillRegistry:
    def __init__(self, root: Optional[str] = None):
        self.root = Path(root or settings().paths.skills_dir)
        self._skills: Dict[str, Skill] = {}
        self.reload()

    def reload(self) -> None:
        self._skills.clear()
        if not self.root.exists():
            return
        for d in sorted(self.root.iterdir()):
            f = d / "SKILL.md"
            if not d.is_dir() or not f.exists():
                continue
            fm = _parse_frontmatter(f.read_text(encoding="utf-8-sig"))
            name = fm.get("name") or d.name
            desc = fm.get("description") or ""
            # spec: non-standard keys live under metadata (the Claude API rejects unknown top-level keys);
            # a bare `depends:` from older skills is still read
            raw = fm.get("metadata.arcnave-depends") or fm.get("depends", "")
            dep = [x.strip() for x in raw.split(",") if x.strip()]
            scripts = sorted(p.name for p in (d / "scripts").glob("*")) if (d / "scripts").exists() else []
            refs = sorted(p.name for p in (d / "references").glob("*")) if (d / "references").exists() else []
            # 2026-11-12: Anthropic's skills are kept verbatim (anthropics/skills, Apache 2.0), so their SKILL.md has
            # no Claude Code `paths:` key; the globs for loading them on an upload live beside it in PATHS_FILE
            raw_paths = fm.get("paths", "")
            if not raw_paths and (d / PATHS_FILE).exists():
                raw_paths = (d / PATHS_FILE).read_text(encoding="utf-8").strip()
            globs = [x.strip() for x in raw_paths.split(",") if x.strip()]
            self._skills[name] = Skill(name, desc, d, dep, scripts, refs, globs)
        # a skill whose dependency is missing is left out of the catalog (agentskills.io: hide unavailable skills)
        for n in [n for n, s in self._skills.items() if any(x not in self._skills for x in s.depends)]:
            del self._skills[n]
        LOADED_NAMES[:] = list(self._skills)

    def get(self, name: str) -> Optional[Skill]:
        return self._skills.get(name)

    def names(self) -> List[str]:
        return list(self._skills)

    def all(self) -> List[Skill]:
        return list(self._skills.values())

    def for_paths(self, rel_paths: List[str]) -> List[str]:
        """Names of the skills whose `paths` globs match any of these /work-relative paths (Claude Code: a skill with
        `paths` loads automatically when Claude reads, writes or edits a matching file)."""
        return [s.name for s in self._skills.values()
                if any(_glob_re(g).match(r) for g in s.paths for r in rel_paths)]

    def materialize(self, name: str, workdir: str, root: Path | None = None) -> None:
        """Copy scripts/references into the sandbox workspace (/work/.skills/<name>), or into `root`/<name> (the
        native backend keeps them outside the user's folder: Sandbox.skills_root)."""
        sk = self.get(name)
        if not sk:
            return
        dst = (Path(root) if root is not None else Path(workdir) / ".skills") / name
        # the whole folder (2026-11-12): Anthropic's skills keep files at the top level too (pdf/forms.md,
        # canvas-design/canvas-fonts/, theme-factory/themes/), and their SKILL.md runs `python scripts/...` from it
        shutil.copytree(sk.path, dst, dirs_exist_ok=True, ignore=shutil.ignore_patterns(*_SKIP))
