"""Rules-first safety screen for student messages (copied, not linked: see README.md).

    from arcnave.safety import screen_input, reply_text
    d = screen_input(question)                 # InputDecision; pure function, no model, no I/O
    if d.blocks_model: text = reply_text(d)    # fixed, reviewed-draft reply (crisis care, refusal, ...)
"""
from .config import SafetyConfig
from .lexicon import Lexicon, LexiconError, default_lexicon, reload_default
from .messages import get_message, pick_language, reply_text, sensitive_footer
from .results import Action, Category, InputDecision, OutputAction, OutputDecision
from .screen import screen_input, screen_output

__all__ = ["Action", "Category", "InputDecision", "Lexicon", "LexiconError", "OutputAction", "OutputDecision",
           "SafetyConfig", "default_lexicon", "get_message", "pick_language", "reload_default", "reply_text",
           "screen_input", "screen_output", "sensitive_footer"]
