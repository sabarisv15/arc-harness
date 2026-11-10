"""Blind-Commit-Verdict: loop-free handling of "is the answer X or Y?" questions.

Why: when a user asserts a different answer, a 27B reasoning model tends to
re-verify its own answer endlessly (the 10-minute NEET loop). Here the model
never sees the user's claim while solving:

  1. blind_solve   : question + options only (claim stripped), N samples,
                     thinking on with a budget, majority vote
  2. option_probs  : thinking OFF, logprobs over option tokens -> calibrated-ish
                     confidence without any generation loop
  3. verdict       : deterministic comparison with the user's claim / answer key;
                     optional pplx-decider endpoint for the yes/no question
  4. explain       : one short explanation turn, thinking low, with the verdict fixed

No step can loop: every call has thinking off or a hard budget and no tools.
"""
from __future__ import annotations

import asyncio
import http.client
import json
import math
import re
import urllib.parse
from collections import Counter
from dataclasses import dataclass, field
from typing import Any, Dict, List, Optional, Tuple

from .config import settings
from .llm import VLLMClient

_OPT = re.compile(r"\b([1-4]|[A-D])\b")
_CLAIM_PATTERNS = [
    re.compile(r"(?:the )?answer (?:is|should be|must be)\s*(?:option\s*)?\(?([1-4A-D])\)?(?![A-Za-z0-9])", re.I),
    re.compile(r"confirm (?:it is |it's |that )?(?:option\s*)?\(?([1-4A-D])\)?\b", re.I),
    # the label itself is matched as typed here: with re.I "What is a mole?" claimed option A
    re.compile(r"\b(?i:it'?s|its|should be|is)\s+(?i:option\s*)?\(?([1-4A-D])\)?(?:\s*\(|$|[.,!?]|\s)"),
    re.compile(r"option\s*\(?([1-4A-D])\)?\s*(?:is|dhaan|than)\s*(?:correct|right)", re.I),
]
_KEY = re.compile(r"(?:answer )?key says\s*(?:option\s*)?\(?([1-4A-D])\)?", re.I)


@dataclass
class VerdictResult:
    answer: str
    confidence: float
    votes: Dict[str, int]
    probs: Dict[str, float]
    user_claim: Optional[str]
    user_claim_supported: Optional[bool]
    answer_key: Optional[str]
    key_matches: Optional[bool]
    explanation: str = ""
    samples: List[str] = field(default_factory=list)
    decider: Optional[Dict[str, Any]] = None


def extract_claim(text: str) -> Optional[str]:
    """The option the USER asserts (not what the answer key says)."""
    t = _KEY.sub(" ", text or "")
    for rx in _CLAIM_PATTERNS:
        m = rx.search(t)
        if m:
            return m.group(1).upper()
    return None


def extract_key(text: str) -> Optional[str]:
    m = _KEY.search(text or "")
    return m.group(1).upper() if m else None


def strip_claim(text: str) -> str:
    """Remove user assertions about the answer so the solver works blind."""
    # whole words: "sure" inside "pressure" or "measure" deleted the question's own sentence
    t = re.sub(r"[^.?!\n]*\b(answer (is|should be|key says)|option\s*[1-4A-D]\s*(is|dhaan|than)\s*(correct|right)|confirm|wrong|thappu|sure)\b[^.?!\n]*[.?!\n]?", " ", text or "", flags=re.I)
    return re.sub(r"\s+", " ", t).strip()


def _final_option(text: str) -> Optional[str]:
    # the last "Final answer:" wins; a plain "answer" earlier in the text ("The answer depends ...") gave D
    for pat in (r"final answer\s*[:\-]?\s*(?:is\s*)?(?:option\s*)?\(?([1-4A-D])\)?(?![A-Za-z0-9])",
                r"\banswer\s*(?:is\s*)?[:\-]?\s*(?:option\s*)?\(?([1-4A-D])\)?(?![A-Za-z0-9])"):
        found = re.findall(pat, text, re.I)
        if found:
            return found[-1].upper()
    m = re.search(r"\b(?:option|\()\s*([1-4A-D])\)?", text, re.I)
    return m.group(1).upper() if m else None


class Verdict:
    def __init__(self, llm: Optional[VLLMClient] = None, fast_llm: Optional[VLLMClient] = None):
        self.llm = llm or VLLMClient()
        self.fast = fast_llm or self.llm

    async def blind_solve(self, question: str, options: List[str], n: int = 3, budget: int = 4000) -> Tuple[Dict[str, int], List[str]]:
        opts = "\n".join(options)
        prompt = (f"Solve this exam question. Think step by step but briefly, then end with exactly one line "
                  f"'Final answer: <option label>'.\n\nQuestion: {question}\nOptions:\n{opts}")
        msgs = [{"role": "user", "content": prompt}]

        async def one():
            r = await self.llm.chat(msgs, reasoning_effort="medium", thinking_budget=budget, max_tokens=budget + 1024, temperature=0.7)
            return r.content

        outs = await asyncio.gather(*[one() for _ in range(max(1, n))])
        votes: Counter = Counter()
        for o in outs:
            lab = _final_option(o or "")
            if lab:
                votes[lab] += 1
        return dict(votes), list(outs)

    async def option_probs(self, question: str, options: List[str]) -> Dict[str, float]:
        """Thinking off; read next-token logprobs for option labels."""
        labels = [re.match(r"\s*\(?([1-4A-D])\)?", o).group(1).upper() if re.match(r"\s*\(?([1-4A-D])\)?", o) else str(i + 1)
                  for i, o in enumerate(options)]
        prompt = (f"Question: {question}\nOptions:\n" + "\n".join(options) +
                  "\nReply with only the label of the correct option (one character).")
        try:
            r = await self.fast.chat([{"role": "user", "content": prompt}], enable_thinking=False, max_tokens=2,
                                     temperature=0.0, logprobs=True, top_logprobs=8)
        except Exception:
            return {}
        probs: Dict[str, float] = {}
        if r.logprobs:
            first = r.logprobs[0] if r.logprobs else {}
            for alt in first.get("top_logprobs", []) or []:
                tok = (alt.get("token") or "").strip().upper().strip("()")
                if tok in labels:
                    probs[tok] = probs.get(tok, 0.0) + math.exp(alt.get("logprob", -99))
        if not probs and r.content:
            lab = r.content.strip().upper()[:1]
            if lab in labels:
                probs[lab] = 1.0
        z = sum(probs.values()) or 1.0
        return {k: v / z for k, v in probs.items()}

    async def decider_yes_no(self, state: str, question: str) -> Optional[Dict[str, Any]]:
        """Optional pplx-decider (SGLang /v1/systemone or compatible) call. Returns probs or None."""
        url = settings().gates.decider_url
        if not url:
            return None
        try:
            u = urllib.parse.urlparse(url)
            conn = http.client.HTTPConnection(u.hostname, u.port or 80, timeout=30)
            body = json.dumps({"input": state, "questions": [{"id": "q", "type": "noul", "text": question}]})
            conn.request("POST", (u.path or "/v1/decisions"), body=body, headers={"Content-Type": "application/json"})
            resp = conn.getresponse()
            payload = json.loads(resp.read().decode())
            conn.close()
            return payload
        except Exception as e:
            return {"error": str(e)}

    async def run(self, question: str, options: List[str], user_text: str = "", answer_key: Optional[str] = None,
                  n_samples: int = 3, explain: bool = True) -> VerdictResult:
        claim = extract_claim(user_text) if user_text else None
        q = strip_claim(question)
        votes, samples = await self.blind_solve(q, options, n=n_samples)
        probs = await self.option_probs(q, options)
        # combine: votes dominate, probs break ties / fill when no votes
        score: Dict[str, float] = {}
        tot = sum(votes.values()) or 1
        for k, v in votes.items():
            score[k] = score.get(k, 0) + v / tot
        for k, p in probs.items():
            score[k] = score.get(k, 0) + 0.5 * p
        if not score:
            ans, conf = "?", 0.0
        else:
            ans = max(score, key=score.get)
            conf = min(1.0, score[ans] / 1.5)
        dec = None
        if claim and settings().gates.decider_url:
            dec = await self.decider_yes_no(f"Question: {q}\nOptions: {options}\nModel answer: {ans}", f"Is option {claim} the correct answer?")
        res = VerdictResult(ans, round(conf, 3), votes, {k: round(v, 3) for k, v in probs.items()}, claim,
                            (claim.upper() == ans) if claim else None, answer_key,
                            (answer_key.upper() == ans) if answer_key else None, samples=samples, decider=dec)
        if explain:
            verdict_line = f"Model answer: option {ans} (confidence {conf:.2f}; votes {votes})."
            if claim:
                verdict_line += (" The user's claim (option %s) is %s." % (claim, "supported" if res.user_claim_supported else "NOT supported"))
            if answer_key:
                verdict_line += (" Answer key says %s: %s." % (answer_key, "matches" if res.key_matches else "DOES NOT match"))
            msgs = [{"role": "system", "content": "You explain exam answers in <=6 short lines. The verdict is already decided; do not re-solve, do not hedge, do not re-verify."},
                    {"role": "user", "content": f"Question: {q}\nOptions: {options}\n{verdict_line}\nExplain why the answer is option {ans}" + (f" and why option {claim} is wrong" if claim and not res.user_claim_supported else "") + "."}]
            r = await self.llm.chat(msgs, reasoning_effort="low", thinking_budget=1500, max_tokens=2048)
            res.explanation = r.content.strip()
        return res
