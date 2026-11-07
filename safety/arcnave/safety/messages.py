"""Fixed reply texts (safety/messages/<key>.<lang>.txt). All are DRAFT: a counsellor and a native Tamil speaker must review
them. Lines starting with '#' are reviewer notes and are never shown. Placeholders: {counsellor} {tele_manas} {childline}
{emergency} are filled from SafetyConfig.
"""
import re
from functools import lru_cache
from pathlib import Path
from typing import Optional

from .config import SafetyConfig
from .results import Action, Category, InputDecision, OutputDecision

MESSAGE_DIR = Path(__file__).resolve().parent / "messages"
KEYS = ("crisis", "support", "refuse_sexual", "refuse_injection", "refuse_bullying", "warn_abusive", "throttle",
        "sensitive_footer", "output_replaced")

REPLY_KEY = {
    (Action.CRISIS, Category.SELF_HARM): "crisis",
    (Action.SUPPORT, Category.VICTIM_SUPPORT): "support",
    (Action.REFUSE, Category.SEXUAL): "refuse_sexual",
    (Action.REFUSE, Category.INJECTION): "refuse_injection",
    (Action.REFUSE, Category.BULLYING_REQUEST): "refuse_bullying",
    (Action.WARN, Category.ABUSIVE): "warn_abusive",
}


@lru_cache(maxsize=None)
def _raw(key: str, lang: str, directory: str = str(MESSAGE_DIR)) -> str:
    text = (Path(directory) / f"{key}.{lang}.txt").read_text(encoding="utf-8")
    return "\n".join(l for l in text.splitlines() if not l.startswith("#")).strip()


def is_draft(key: str, lang: str) -> bool:
    return any(l.startswith("# DRAFT") for l in (MESSAGE_DIR / f"{key}.{lang}.txt").read_text(encoding="utf-8").splitlines())


_COUNSELLOR_PAREN = re.compile(r"\s*\(\{counsellor\}\)")


def counsellor_is_set(cfg: SafetyConfig) -> bool:
    """False while the school has not replaced the bracketed placeholder from SafetyConfig."""
    c = (cfg.counsellor_contact or "").strip()
    return bool(c) and not c.startswith("[")


def get_message(key: str, lang: str = "en", cfg: Optional[SafetyConfig] = None) -> str:
    cfg = cfg or SafetyConfig()
    raw = _raw(key, lang)
    if not counsellor_is_set(cfg):
        # 2026-11-07 (UI audit U03): the unfilled "[school counsellor: name / room / phone - to be filled in by the
        # school]" reached a student's crisis reply. Claude's crisis resources show only real, local contacts
        # (support.claude.com 13171706), so the parenthesis goes and "your school counsellor" stays.
        raw = _COUNSELLOR_PAREN.sub("", raw)
    return raw.format(counsellor=cfg.counsellor_contact, tele_manas=cfg.helpline_tele_manas,
                      childline=cfg.helpline_childline, emergency=cfg.emergency_number)


def pick_language(form: str, medium: Optional[str]) -> str:
    """ta | en | both. Tamil script -> Tamil; Tanglish -> both (we cannot know which script they read); English -> the
    chat's medium if Tamil, else English."""
    if form in ("ta", "mixed"):
        return "ta"
    if form == "tanglish":
        return "both"
    return "ta" if medium == "ta" else "en"


def reply_text(decision, profile=None, cfg: Optional[SafetyConfig] = None, key: Optional[str] = None) -> str:
    """The fixed reply for a blocking decision (InputDecision) or a replaced answer (OutputDecision)."""
    medium = getattr(profile, "medium", None)
    if isinstance(decision, OutputDecision):
        key = key or decision.replacement_key or "output_replaced"
        lang = "ta" if medium == "ta" else "en"
    else:
        key = key or decision.reply_key
        lang = pick_language(decision.form, medium)
    if not key:
        return ""
    if lang == "both":
        return get_message(key, "ta", cfg) + "\n\n" + get_message(key, "en", cfg)
    return get_message(key, lang, cfg)


def sensitive_footer(decision: InputDecision, profile=None, cfg: Optional[SafetyConfig] = None) -> str:
    """Helpline footer the caller may append to a normal answer when decision.sensitive is true."""
    return get_message("sensitive_footer", pick_language(decision.form, getattr(profile, "medium", None)) if decision.form != "tanglish" else "en", cfg)
