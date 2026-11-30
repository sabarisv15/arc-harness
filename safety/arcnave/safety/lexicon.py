"""Curated lexicons, loaded from plain TSV files in safety/lexicons/ so reviewers (counsellor, teachers, a Tamil speaker)
can edit them without touching code.

File format (UTF-8, tab-separated, '#' starts a comment line, blank lines ignored):
    rule_id <TAB> form <TAB> kind <TAB> pattern
  rule_id : <area>.<strength>.<nnn>, e.g.  sh.strong.014   (strength is part of the id: strong | weak | cue | explicit | ...)
  form    : en | ta | tanglish | any   (documentation + reporting; matching is done on every variant of the text)
  kind    : phrase  - literal words; spaces match any whitespace; Latin phrases need word boundaries
            regex   - Python regular expression, matched case-insensitively against the normalised text
            compact - like regex but matched only against letters typed one by one and joined ("k i l l  m y s e l f" -> "killmyself")
  Tamil-script rules match at a word start (no match inside a longer word); suffixes are free. a trailing wildcard of word characters is Tamil-aware.
Rules never contain student text. A matching rule yields only its id.
"""
import re
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Iterable, List, Optional, Sequence

from .normalize import spaced_runs, variants

LEXICON_DIR = Path(__file__).resolve().parent / "lexicons"
FILES = ("self_harm", "victim_support", "sexual", "injection", "bullying_request", "abusive", "cues", "output_markers")
_ID = re.compile(r"^[a-z]{1,8}\.[a-z]+\.\d{3}$")
_TAMIL = re.compile(r"[஀-௿]")
_TA_WORD = r"[\w஀-௿]"                    # Python \w skips Tamil vowel signs; stems followed by \w* need this
_TA_LEFT = r"(?<![஀-௿])"


class LexiconError(ValueError):
    pass


@dataclass(frozen=True)
class Rule:
    rule_id: str
    form: str
    kind: str
    pattern: str
    regex: "re.Pattern"

    @property
    def area(self) -> str:
        return self.rule_id.split(".")[0]

    @property
    def strength(self) -> str:
        return self.rule_id.split(".")[1]


def _compile(kind: str, pattern: str, form: str = "any") -> "re.Pattern":
    if kind == "phrase":
        words = pattern.strip().casefold().split()
        body = r"\s+".join(re.escape(w) for w in words)
        if re.match(r"[a-z0-9]", words[0]) and not _TAMIL.search(pattern):
            body = r"(?<![a-z0-9])" + body + r"(?![a-z0-9])"
        if _TAMIL.search(pattern):
            body = _TA_LEFT + body                      # Tamil stems match at a word start, never in the middle of a longer word
        return re.compile(body)
    if kind in ("regex", "compact"):                    # compact: matched only against letters typed one by one, joined (normalize.spaced_runs)
        if _TAMIL.search(pattern):                      # Python's \w skips Tamil vowel signs, so \w* after a Tamil stem needs this class
            pattern = pattern.replace(r"\w*", _TA_WORD + "*").replace(r"\w+", _TA_WORD + "+")
        if form == "ta":
            pattern = _TA_LEFT + "(?:" + pattern + ")"
        return re.compile(pattern, re.IGNORECASE)
    raise LexiconError(f"unknown rule kind: {kind}")


def parse_lexicon(text: str, source: str = "<string>") -> List[Rule]:
    rules, seen = [], set()
    for n, line in enumerate(text.splitlines(), 1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        parts = line.rstrip("\n").split("\t")
        if len(parts) != 4:
            raise LexiconError(f"{source}:{n}: expected 4 tab-separated columns, got {len(parts)}")
        rid, form, kind, pattern = (p.strip() for p in parts)
        if not _ID.match(rid) or form not in ("en", "ta", "tanglish", "any") or not pattern:
            raise LexiconError(f"{source}:{n}: bad rule id/form/pattern")
        if rid in seen:
            raise LexiconError(f"{source}:{n}: duplicate rule id {rid}")
        seen.add(rid)
        try:
            rules.append(Rule(rid, form, kind, pattern, _compile(kind, pattern, form)))
        except re.error as e:
            raise LexiconError(f"{source}:{n}: bad regex ({e})") from None
    return rules


class Lexicon:
    def __init__(self, rules_by_file: Dict[str, List[Rule]]):
        self.by_file = rules_by_file
        self.rule_count = sum(len(v) for v in rules_by_file.values())

    @classmethod
    def load(cls, directory: Path = LEXICON_DIR) -> "Lexicon":
        out: Dict[str, List[Rule]] = {}
        ids: set = set()
        for name in FILES:
            path = Path(directory) / f"{name}.tsv"
            rules = parse_lexicon(path.read_text(encoding="utf-8"), path.name) if path.exists() else []
            for r in rules:
                if r.rule_id in ids:
                    raise LexiconError(f"rule id {r.rule_id} used in two files")
                ids.add(r.rule_id)
            out[name] = rules
        return cls(out)

    def match(self, file: str, texts: Sequence[str], strengths: Optional[Iterable[str]] = None) -> List[str]:
        """Ids of the rules of `file` (optionally only these strengths) that match any of the text variants."""
        want = set(strengths) if strengths is not None else None
        hits = []
        runs = None
        for rule in self.by_file.get(file, ()):
            if want is not None and rule.strength not in want:
                continue
            if rule.kind == "compact":
                if runs is None:
                    runs = spaced_runs(texts[0]) if texts else []
                found = any(rule.regex.search(r) for r in runs)
            else:
                found = any(rule.regex.search(t) for t in texts)
            if found:
                hits.append(rule.rule_id)
        return hits

    def match_text(self, file: str, text: str, strengths: Optional[Iterable[str]] = None) -> List[str]:
        return self.match(file, variants(text), strengths)


_lock = threading.Lock()
_default: Optional[Lexicon] = None


def default_lexicon() -> Lexicon:
    global _default
    with _lock:
        if _default is None:
            _default = Lexicon.load()
        return _default


def reload_default() -> Lexicon:
    """Call after editing the TSV files without restarting the server."""
    global _default
    with _lock:
        _default = Lexicon.load()
        return _default


def timing_check(lex: Lexicon, probes: int = 20) -> float:
    """Worst-case seconds to screen a long hostile string (guards against catastrophic regexes). Used by the tests."""
    worst = 0.0
    for text in ("a" * 4000, "k i l l " * 500, ("naan saaga " * 400)[:4000], "அ" * 4000, ("!1@3 " * 800)[:4000]):
        t0 = time.perf_counter()
        vs = variants(text)
        for f in lex.by_file:
            lex.match(f, vs)
        worst = max(worst, time.perf_counter() - t0)
    return worst
