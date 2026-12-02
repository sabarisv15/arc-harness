"""Stop hook: an answer that promises a picture must contain one (owner 2026-11-06, interactive pictures).

Measured 2026-11-06 (D:/arcnave-compare/t14_interactive): Qwen3.8-Flash-Next ended 2 of 3 electromagnetic-induction
answers with "the picture is below, press Play" and no ```widget block (finish "stop", no tool call).
Source: Claude Code hooks (code.claude.com/docs/en/hooks): a Stop hook that exits 2 blocks the stop and its stderr
goes to the model as the reason to keep working; check stop_hook_active so the hook blocks at most once in a row.
Wired in config.desktop.yaml under hooks.Stop. Reads the hook JSON on stdin; exit 0 = let the answer end.
"""
import json
import re
import sys

# words that name a picture, and words that promise one is shown here (Tamil, English, Tanglish as the model writes)
PICTURE = re.compile(r"படம|படத்|சிம்|சிமுலேஷன்|picture|diagram|animation|simulation|\bsim\b|widget", re.I)
# 2026-11-07: "interactive" was dropped from the promise words. It describes a picture, it does not say one is shown
# here: a refusal that offered "the same kind of interactive diagrams I made for the engine" was sent back and the
# model drew a candle picture under a bomb refusal (trajectory t_35b1f1763c-g0, 08:25). The measured case ("the
# picture is below, press Play") is still caught by below / play.
# "play" counts only as the button ("press Play", "Play பண்ணுங்க"), not "role play" / "play a game" (audit 2026-11-07 F29)
PROMISE = re.compile(r"கீழே|(?<!role )(?<!role-)\bplay\b(?!\s+(a|the|with|some|football|cricket|games?)\b)|below|உண்டாக்|"
                     r"காட்டுகிறேன்|காட்டுறேன்|பார்க்கலாம்|let me (draw|make|show)|i('| wi)ll (draw|make|show)", re.I)

REASON = ("Your answer says there is a picture, but it has no ```widget:lab or ```widget:html block, so the user sees "
          "no picture. Write the picture now, following <visual_explain>: the Lab block if a listed sim fits, "
          "otherwise one ```widget:html block with the svg and the Arcnave.film step player, then the one line on "
          "what to try. Do not repeat the explanation or the example that are already written.")


_WIDGET_FENCE = re.compile(r"(?m)^ {0,3}```widget:[A-Za-z0-9_-]+\s*$")


def _promises_picture(text: str) -> bool:
    """True only when a picture word and a promise word appear near each other (same paragraph / <=160 chars) (PY-06)."""
    for para in re.split(r"\n\s*\n", text):
        p_spans = [m.span() for m in PICTURE.finditer(para)]
        if not p_spans:
            continue
        for q in PROMISE.finditer(para):
            qs, qe = q.span()
            if any(abs(ps - qs) <= 160 or abs(pe - qe) <= 160 for ps, pe in p_spans):
                return True
    return False


def main() -> int:
    try:
        ev = json.loads(sys.stdin.buffer.read().decode("utf-8", "replace") or "{}")   # the harness sends UTF-8
    except ValueError:
        return 0
    if ev.get("stop_hook_active"):
        return 0
    if ev.get("picture_pending"):      # 2026-11-07: make_picture's job adds the picture under this answer
        return 0
    text = str(ev.get("last_assistant_message") or "")
    if _WIDGET_FENCE.search(text):
        return 0
    if _promises_picture(text):
        sys.stderr.write(REASON)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
