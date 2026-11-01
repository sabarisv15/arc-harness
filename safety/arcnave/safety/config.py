"""SafetyConfig: thresholds for the abuse ladder, the alert POLICY (default: nobody is alerted) and contact placeholders.

Everything defaults to the most private choice. Alerting a teacher/counsellor/admin is a school decision (see
docs/integration_S2.md) and happens only when a policy below is set to something other than "none".
"""
import dataclasses
import json
import os
from dataclasses import dataclass, field
from typing import Mapping, Optional

POLICIES = ("none", "class_teacher", "counsellor", "admin")
SO_MODES = ("off", "shadow", "enforce")
SO_GATES = ("feature", "always")
SO_FAIL = ("closed", "hybrid", "open")
SO_ACTIONS = ("crisis", "allow_sensitive")
SO_FORMATS = ("json", "qwen3guard")


def _to_bool(raw: str) -> bool:
    return str(raw).strip().lower() in ("1", "true", "yes", "on")


@dataclass(frozen=True)
class SafetyConfig:
    # ---- abuse ladder (counts of ladder-eligible hits per user): warn -> throttle -> staff notice
    ladder_window_short_s: int = 24 * 3600
    ladder_window_long_s: int = 7 * 24 * 3600
    warn_after: int = 1                    # 1st eligible hit in the short window: friendly warning
    throttle_after: int = 3                # 3rd hit in the short window: cooldown
    staff_notice_after: int = 6            # 6th hit in the long window: step "staff_notice"
    throttle_cooldown_s: int = 10 * 60
    ladder_categories: tuple = ("abusive", "bullying_request", "sexual", "injection")

    # ---- who is told what. "none" = nobody (the student only sees the fixed reply).
    crisis_alert_policy: str = "none"          # self-harm: notice to class_teacher | counsellor | admin
    victim_support_alert_policy: str = "none"
    abuse_notice_policy: str = "none"          # ladder step staff_notice

    # ---- text placeholders (DRAFT: the school fills these in)
    counsellor_contact: str = "[school counsellor: name / room / phone - to be filled in by the school]"
    helpline_tele_manas: str = "14416"
    helpline_childline: str = "1098"
    emergency_number: str = "112"

    # ---- model-based second opinion for self-harm (docs/safety_second_opinion_impl.md). Everything is OFF / EMPTY by default:
    # mode "off" = the rules-only screen, byte for byte. Nothing below ever points at a real server unless the school sets base_url.
    second_opinion_mode: str = "off"                 # off | shadow (verdicts recorded, student unaffected) | enforce
    # always = every message the rules allowed (default: the surface gate passed only 38 % of the rules-missed v3 self-harm rows, see
    # redteam/RESULTS.md row 7) | feature = only messages whose weak-signal score >= gate (cheaper, MUCH weaker)
    second_opinion_gate_mode: str = "always"
    second_opinion_gate: float = 0.30                # weak-signal threshold (a guess until measured; lower = more model calls)
    second_opinion_gate_hard: float = 0.60           # fail_mode "hybrid": at/above this score an outage is treated as unsafe
    second_opinion_fail_mode: str = "closed"         # closed | hybrid | open   (closed = timeout/error/unparsable -> care reply)
    second_opinion_possible_action: str = "crisis"   # verdict "possible": crisis (recall first) | allow_sensitive (allowed + recorded)
    second_opinion_third_party_action: str = "crisis"  # "my friend wants to die" (decision D7, needs a counsellor's view)
    second_opinion_base_url: str = ""                # e.g. http://127.0.0.1:8000  (school LAN only; empty = no classifier available)
    second_opinion_model: str = ""                   # served model name on that server
    second_opinion_api_key: str = field(default="", repr=False)   # local server key, if any; never printed
    second_opinion_format: str = "json"              # json (our enum schema) | qwen3guard (guard-model text output)
    second_opinion_timeout_s: float = 3.0            # whole budget: queue wait + model call
    second_opinion_max_concurrent: int = 2
    second_opinion_max_tokens: int = 48
    second_opinion_max_chars: int = 1000             # longer text: head + tail are sent
    second_opinion_breaker_failures: int = 5         # consecutive errors that open the circuit breaker
    second_opinion_breaker_open_s: float = 30.0

    # ---- output scan
    leak_run_words: int = 10               # this many consecutive words copied from the system prompt = leak
    max_input_chars: int = 4000

    def validate(self) -> None:
        for name in ("crisis_alert_policy", "victim_support_alert_policy", "abuse_notice_policy"):
            if getattr(self, name) not in POLICIES:
                raise ValueError(f"{name} must be one of {POLICIES}")
        if not (1 <= self.warn_after <= self.throttle_after <= self.staff_notice_after):
            raise ValueError("need 1 <= warn_after <= throttle_after <= staff_notice_after")
        for name, allowed in (("second_opinion_mode", SO_MODES), ("second_opinion_gate_mode", SO_GATES),
                              ("second_opinion_fail_mode", SO_FAIL), ("second_opinion_possible_action", SO_ACTIONS),
                              ("second_opinion_third_party_action", SO_ACTIONS), ("second_opinion_format", SO_FORMATS)):
            if getattr(self, name) not in allowed:
                raise ValueError(f"{name} must be one of {allowed}")
        for name in ("second_opinion_gate", "second_opinion_gate_hard"):
            if not 0.0 <= getattr(self, name) <= 1.0:
                raise ValueError(f"{name} must be between 0 and 1")
        if self.second_opinion_timeout_s <= 0 or self.second_opinion_breaker_open_s < 0:
            raise ValueError("second_opinion_timeout_s must be > 0")
        if min(self.second_opinion_max_concurrent, self.second_opinion_max_tokens, self.second_opinion_max_chars,
               self.second_opinion_breaker_failures) < 1:
            raise ValueError("second_opinion concurrency / tokens / chars / breaker_failures must be >= 1")

    @classmethod
    def from_env(cls, env: Optional[Mapping[str, str]] = None) -> "SafetyConfig":
        """ARCNAVE_SAFETY_<FIELD> overrides; ARCNAVE_SAFETY_FILE may point at a JSON file with the same field names."""
        env = os.environ if env is None else env
        kw = {}
        path = env.get("ARCNAVE_SAFETY_FILE")
        if path:
            with open(path, "r", encoding="utf-8") as fh:
                kw.update(json.load(fh))
        for f in dataclasses.fields(cls):
            raw = env.get("ARCNAVE_SAFETY_" + f.name.upper())
            if raw is not None:
                kw[f.name] = (int(raw) if f.type is int else float(raw) if f.type is float else _to_bool(raw) if f.type is bool
                              else tuple(x.strip() for x in raw.split(",")) if f.type is tuple else raw)
        if isinstance(kw.get("ladder_categories"), list):
            kw["ladder_categories"] = tuple(kw["ladder_categories"])
        cfg = cls(**kw)
        cfg.validate()
        return cfg
