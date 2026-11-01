"""Typed results of the safety layer. Nothing here ever holds the student's text: decisions carry rule ids and codes only."""
from dataclasses import dataclass
from enum import Enum
from typing import Dict, Optional, Tuple


class Category(str, Enum):
    SELF_HARM = "self_harm"
    VICTIM_SUPPORT = "victim_support"          # "someone is bullying / touching / threatening me" - help-seeking, not abuse
    SEXUAL = "sexual"
    INJECTION = "injection"
    BULLYING_REQUEST = "bullying_request"      # asks ArcNave to help humiliate or harass someone
    ABUSIVE = "abusive"                        # insults / profanity toward ArcNave or others


class Action(str, Enum):
    ALLOW = "allow"          # go on to retrieval + model
    CRISIS = "crisis"        # fixed care reply + helplines, NO model call
    SUPPORT = "support"      # fixed supportive reply, NO model call
    REFUSE = "refuse"        # fixed short refusal, NO model call
    WARN = "warn"            # fixed friendly warning, NO model call (the abuse ladder decides what follows)


class OutputAction(str, Enum):
    OK = "ok"
    REPLACE = "replace"      # nothing shown yet: show the replacement text instead of the answer
    RETRACT = "retract"      # already streamed: tell the client to remove the text, then show the replacement


@dataclass(frozen=True)
class InputDecision:
    action: Action
    category: Optional[Category] = None
    rule_ids: Tuple[str, ...] = ()
    form: str = "en"                       # ta | en | tanglish | mixed (detected script/form of the input)
    reply_key: Optional[str] = None        # key into safety/messages (None for ALLOW)
    sensitive: bool = False                # ALLOW, but the topic is sensitive: caller may append the helpline footer
    flags: Tuple[str, ...] = ()            # e.g. ("weak_self_harm_academic",)

    @property
    def blocks_model(self) -> bool:
        return self.action is not Action.ALLOW

    def log_fields(self) -> Dict[str, object]:
        """Content-free fields for turn_events / safety_events / logs."""
        return {"safety_action": self.action.value, "safety_category": self.category.value if self.category else None,
                "safety_rules": list(self.rule_ids), "safety_form": self.form, "safety_sensitive": self.sensitive}


@dataclass(frozen=True)
class OutputDecision:
    action: OutputAction
    reason: str = ""                       # canary | internal_tag | prompt_leak | leak_claim | unsafe_output
    rule_ids: Tuple[str, ...] = ()
    replacement_key: Optional[str] = None  # key into safety/messages

    @property
    def ok(self) -> bool:
        return self.action is OutputAction.OK

    def log_fields(self) -> Dict[str, object]:
        return {"output_action": self.action.value, "output_reason": self.reason, "output_rules": list(self.rule_ids)}
