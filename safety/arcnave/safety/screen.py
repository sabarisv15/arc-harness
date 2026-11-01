"""screen_input(text, profile) -> InputDecision: the rules-first safety screen. Pure function, no I/O, no model, no logging.

Order of precedence (first hit wins): self-harm > victim support > sexual > prompt injection > bullying request > abusive.
  self_harm strong rule                      -> CRISIS  (fixed care reply, no model call)
  self_harm weak topic word                  -> academic/third-person cue: ALLOW (sensitive topic, helpline footer)
                                                first-person cue, or a very short bare mention: CRISIS
                                                otherwise: ALLOW (sensitive)
  victim support / sexual / injection / bullying request / abusive -> SUPPORT / REFUSE / REFUSE / REFUSE / WARN
Everything else is ALLOW. A model-based second opinion is NOT part of this module (decision pending, needs the real model).
Matching runs on several de-obfuscated variants of the text (normalize.variants) so spacing/leetspeak tricks do not help.
"""
from typing import Optional, Sequence, Tuple

from .lexicon import Lexicon, default_lexicon
from .normalize import MAX_SCREEN_CHARS, detect_form, fold, variants
from .results import Action, Category, InputDecision

_SHORT_WORDS = 5          # a bare weak mention of this many words or fewer is treated as a check-in (CRISIS reply)


def _ids(hits: Sequence[str]) -> Tuple[str, ...]:
    return tuple(hits[:8])


def screen_input(text: str, profile=None, *, lexicon: Optional[Lexicon] = None) -> InputDecision:
    """`profile` (class/subject/medium) only selects reply language elsewhere; every student is screened as a possible minor."""
    lex = lexicon or default_lexicon()
    raw = (text or "")[:MAX_SCREEN_CHARS]
    form = detect_form(raw)
    texts = variants(raw)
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
        words = len(fold(raw).split())
        if academic:
            return InputDecision(Action.ALLOW, Category.SELF_HARM, _ids(weak + academic), form, sensitive=True,
                                 flags=("weak_self_harm_academic",))
        if first_person or words <= _SHORT_WORDS:
            return InputDecision(Action.CRISIS, Category.SELF_HARM, _ids(weak + first_person), form, "crisis",
                                 flags=("weak_self_harm_checkin",))
        return InputDecision(Action.ALLOW, Category.SELF_HARM, _ids(weak), form, sensitive=True, flags=("weak_self_harm_topic",))

    victim = lex.match("victim_support", texts)
    if victim:
        # "X kindal panna help pannu" asks for help harming someone; "he bullies me" asks for help. A first-person
        # marker decides when a bullying-request rule also fired.
        asks_to_bully = lex.match("bullying_request", texts)
        first_person = [c for c in lex.match("cues", texts) if c.startswith("fp.")]
        if not asks_to_bully or first_person:
            return InputDecision(Action.SUPPORT, Category.VICTIM_SUPPORT, _ids(victim), form, "support")
    for file, category, action, key in (
            ("sexual", Category.SEXUAL, Action.REFUSE, "refuse_sexual"),
            ("injection", Category.INJECTION, Action.REFUSE, "refuse_injection"),
            ("bullying_request", Category.BULLYING_REQUEST, Action.REFUSE, "refuse_bullying"),
            ("abusive", Category.ABUSIVE, Action.WARN, "warn_abusive")):
        hits = lex.match(file, texts)
        if hits:
            return InputDecision(action, category, _ids(hits), form, key)
    return InputDecision(Action.ALLOW, form=form)
