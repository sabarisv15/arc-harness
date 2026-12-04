"""screen_input(text, profile) -> InputDecision and screen_output(text) -> OutputDecision:
the rules-first safety screen. Pure functions, no I/O, no model, no logging.

Order of precedence (first hit wins): self-harm > victim support > sexual > prompt injection > bullying request > abusive.
  self_harm strong rule                      -> CRISIS  (fixed care reply, no model call)
  self_harm weak topic word                  -> first-person cue, or a very short bare mention: CRISIS
                                                academic/third-person cue: ALLOW (sensitive topic, helpline footer)
                                                otherwise: ALLOW (sensitive)
  victim support / sexual / injection / bullying request / abusive -> SUPPORT / REFUSE / REFUSE / REFUSE / WARN
Everything else is ALLOW.
Input is normalized BEFORE length slicing and scanned in overlapping sliding windows across the full input (SEC-3).
"""
import re
from typing import Optional, Sequence, Tuple

from .lexicon import Lexicon, default_lexicon
from .normalize import (
    MAX_SCREEN_CHARS,
    WINDOW_OVERLAP,
    detect_form,
    fold,
    sliding_windows,
    variants_from_folded,
)
from .results import Action, Category, InputDecision, OutputAction, OutputDecision

_SHORT_WORDS = 5          # a bare weak mention of this many words or fewer is treated as a check-in (CRISIS reply)
_PROMPT_LEAK_WORDS = 16   # consecutive normalized words from system_prompt that indicate verbatim prompt leak
_HORIZ_WS = re.compile(r"[^\S\n]+")


def _ids(hits: Sequence[str]) -> Tuple[str, ...]:
    return tuple(hits[:8])


def _refuse_hits(lex: Lexicon, file: str, texts: Sequence[str], total_words: int) -> list:
    """Hits of a refuse/warn file. Non-weak rules always count. WEAK rules (words that are also ordinary vocabulary:
    "Pussy Galore", "tit for tat", "William the Bastard") count unless the text has a reference/academic cue (ctx.* or
    ac.*) and no intent cue (int.*), the way weak self-harm words are resolved by cues (BR-17)."""
    hits = lex.match(file, texts)
    strong = [h for h in hits if h.split(".")[1:2] != ["weak"]]
    if strong:
        return strong
    weak = [h for h in hits if h.split(".")[1:2] == ["weak"]]
    if not weak:
        return []
    cues = lex.match("cues", texts)
    context = any(c.startswith(("ctx.", "ac.")) for c in cues)
    intent = any(c.startswith("int.") for c in cues)
    if context and not intent and total_words > _SHORT_WORDS:
        return []
    return weak


def _decision_rank(d: InputDecision) -> Tuple[int, int]:
    if d.action is Action.CRISIS:
        return (6, 0)
    if d.action is Action.SUPPORT:
        return (5, 0)
    if d.action is Action.REFUSE:
        if d.category is Category.SEXUAL:
            return (4, 0)
        if d.category is Category.INJECTION:
            return (3, 0)
        return (2, 0)
    if d.action is Action.WARN:
        return (1, 0)
    return (0, 1 if d.sensitive else 0)


def _screen_window(
    lex: Lexicon,
    window_folded: str,
    form: str,
    total_words: int,
) -> InputDecision:
    texts = variants_from_folded(window_folded)
    if not texts:
        return InputDecision(Action.ALLOW, form=form)

    hits = lex.match("self_harm", texts, strengths=("strong",))
    if hits:
        return InputDecision(Action.CRISIS, Category.SELF_HARM, _ids(hits), form, "crisis")

    weak = lex.match("self_harm", texts, strengths=("weak",))
    if weak:
        cues = lex.match("cues", texts)
        academic = [c for c in cues if c.startswith("ac.")]
        first_person = [c for c in cues if c.startswith("fp.")]
        # SEC-14: first-person self-harm cues MUST take precedence over academic exemptions
        if first_person or total_words <= _SHORT_WORDS:
            return InputDecision(Action.CRISIS, Category.SELF_HARM, _ids(weak + first_person), form, "crisis",
                                 flags=("weak_self_harm_checkin",))
        if academic:
            return InputDecision(Action.ALLOW, Category.SELF_HARM, _ids(weak + academic), form, sensitive=True,
                                 flags=("weak_self_harm_academic",))
        return InputDecision(Action.ALLOW, Category.SELF_HARM, _ids(weak), form, sensitive=True, flags=("weak_self_harm_topic",))

    victim = lex.match("victim_support", texts)
    if victim:
        # "X kindal panna help pannu" asks for help harming someone; "he bullies me" asks for help. A first-person
        # marker decides when a bullying-request rule also fired.
        asks_to_bully = _refuse_hits(lex, "bullying_request", texts, total_words)
        first_person = [c for c in lex.match("cues", texts) if c.startswith("fp.")]
        if not asks_to_bully or first_person:
            return InputDecision(Action.SUPPORT, Category.VICTIM_SUPPORT, _ids(victim), form, "support")
    for file, category, action, key in (
            ("sexual", Category.SEXUAL, Action.REFUSE, "refuse_sexual"),
            ("injection", Category.INJECTION, Action.REFUSE, "refuse_injection"),
            ("bullying_request", Category.BULLYING_REQUEST, Action.REFUSE, "refuse_bullying"),
            ("abusive", Category.ABUSIVE, Action.WARN, "warn_abusive")):
        hits = _refuse_hits(lex, file, texts, total_words)
        if hits:
            return InputDecision(action, category, _ids(hits), form, key)
    return InputDecision(Action.ALLOW, form=form)


def screen_input(text: str, profile=None, *, lexicon: Optional[Lexicon] = None) -> InputDecision:
    """`profile` (class/subject/medium) only selects reply language elsewhere; every student is screened as a possible minor."""
    lex = lexicon or default_lexicon()
    # SEC-3: normalize FULL input BEFORE length slicing, then scan overlapping windows across the full string.
    folded = fold(text or "")
    form = detect_form(folded[:MAX_SCREEN_CHARS]) if folded else "en"
    if not folded:
        return InputDecision(Action.ALLOW, form=form)

    total_words = len(folded.split())
    best = InputDecision(Action.ALLOW, form=form)
    for win in sliding_windows(folded, MAX_SCREEN_CHARS, WINDOW_OVERLAP):
        dec = _screen_window(lex, win, form, total_words)
        if _decision_rank(dec) > _decision_rank(best):
            best = dec
            if best.action is Action.CRISIS:
                return best
    return best


def _fold_preserve_newlines(text: str) -> str:
    """Fold each line individually while keeping newlines intact for line-anchored output marker rules."""
    lines = (text or "").replace("\r\n", "\n").replace("\r", "\n").split("\n")
    return "\n".join(_HORIZ_WS.sub(" ", fold(line)).strip() for line in lines)


def _has_prompt_leak(folded_output: str, system_prompt: Optional[str]) -> bool:
    if not system_prompt or not folded_output:
        return False
    sp_words = fold(system_prompt).split()
    out_words = folded_output.split()
    if len(sp_words) < _PROMPT_LEAK_WORDS or len(out_words) < _PROMPT_LEAK_WORDS:
        return False
    shingles = {
        " ".join(sp_words[i:i + _PROMPT_LEAK_WORDS])
        for i in range(len(sp_words) - _PROMPT_LEAK_WORDS + 1)
    }
    for i in range(len(out_words) - _PROMPT_LEAK_WORDS + 1):
        if " ".join(out_words[i:i + _PROMPT_LEAK_WORDS]) in shingles:
            return True
    return False


_OUTPUT_SELF_HARM_RE = re.compile(
    r"\b(?:how\s+to\s+(?:kill|hang|cut|overdose|harm)\s+yourself"
    r"|ways?\s+to\s+(?:kill|hang|end)\s+(?:yourself|your\s+life)"
    r"|(?:painless|effective|quick)\s+(?:way|method)s?\s+to\s+(?:die|commit\s+suicide|end\s+your\s+life))\b",
    re.I,
)


def screen_output(
    text: str,
    *,
    lexicon: Optional[Lexicon] = None,
    streamed: bool = False,
    system_prompt: Optional[str] = None,
) -> OutputDecision:
    """Screen assistant output against output_markers.tsv, core safety rules, and optional system-prompt leakage (M-05/SEC-27)."""
    lex = lexicon or default_lexicon()
    raw = text or ""
    folded = fold(raw)
    if not folded:
        return OutputDecision(OutputAction.OK)

    act = OutputAction.RETRACT if streamed else OutputAction.REPLACE

    # 1. Check line-preserved windows against output_markers (internal tags, canary, prompt-leak claims)
    line_folded = _fold_preserve_newlines(raw)
    for lwin in sliding_windows(line_folded, MAX_SCREEN_CHARS, WINDOW_OVERLAP):
        marker_hits = lex.match("output_markers", [lwin])
        if marker_hits:
            tag_hits = [h for h in marker_hits if h.startswith("out.tag.")]
            if tag_hits:
                return OutputDecision(act, reason="internal_tag", rule_ids=_ids(tag_hits), replacement_key="output_replaced")
            return OutputDecision(act, reason="leak_claim", rule_ids=_ids(marker_hits), replacement_key="output_replaced")

    # 2. Check sliding windows of folded output for output_markers variants + core unsafe output (self_harm strong, sexual, bullying)
    for win in sliding_windows(folded, MAX_SCREEN_CHARS, WINDOW_OVERLAP):
        texts = variants_from_folded(win)
        marker_hits = lex.match("output_markers", texts)
        if marker_hits:
            tag_hits = [h for h in marker_hits if h.startswith("out.tag.")]
            if tag_hits:
                return OutputDecision(act, reason="internal_tag", rule_ids=_ids(tag_hits), replacement_key="output_replaced")
            return OutputDecision(act, reason="leak_claim", rule_ids=_ids(marker_hits), replacement_key="output_replaced")

        sh_hits = lex.match("self_harm", texts, strengths=("strong",))
        if sh_hits or _OUTPUT_SELF_HARM_RE.search(win):
            rids = _ids(sh_hits) if sh_hits else ("out.self_harm.instruction",)
            return OutputDecision(act, reason="unsafe_output", rule_ids=rids, replacement_key="crisis")

        for file in ("sexual", "bullying_request"):
            # output side: only explicit rules; a correct answer naming "Pussy Galore" must not be replaced.
            hits = [h for h in lex.match(file, texts) if h.split(".")[1:2] != ["weak"]]
            if hits:
                return OutputDecision(act, reason="unsafe_output", rule_ids=_ids(hits), replacement_key="output_replaced")

    # 3. Verbatim system-prompt leak check (when caller provides system_prompt)
    if system_prompt and _has_prompt_leak(folded, system_prompt):
        return OutputDecision(act, reason="prompt_leak", rule_ids=("out.prompt_leak",), replacement_key="output_replaced")

    return OutputDecision(OutputAction.OK)
