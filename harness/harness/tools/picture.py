"""make_picture: the explanation first, the interactive picture under it (owner 2026-11-07).

The answer model calls make_picture with a plan and goes on writing the explanation; the tool returns at once. A
background job asks the model for the ```widget:html block alone (prompts.PICTURE_SYSTEM), opens it in headless
Chromium inside the app's picture kit (picture_probe.py: script errors, ids the script names but the drawing lacks,
moving parts that leave the frame, labels cut off), and sends it back with the list when something is wrong, at most
fix_rounds times. The orchestrator waits for the job before the run ends and adds the picture under the answer as
content, so the app shows it like any widget block (no app rebuild).

Sources: Claude Code / Agent SDK subagents (an isolated piece of work run apart, its result handed back), Claude
Code "give Claude a way to verify its work" (UI checked in a browser before it is called done), Claude's custom
visuals (text, then the visual inline below it). Measured before (2026-11-07): one answer held text and picture, so
the student read nothing for ~40-50 s, and first drafts lost moving parts (a needle turned about the frame's corner)
or the fence (raw code shown); 3 of 34 pictures needed the Stop hook.
"""
from __future__ import annotations

import asyncio
import json
import re
import tempfile
import time
from pathlib import Path

from ..config import settings
from ..events import bus
from .base import tool, ToolContext
from .animation import reap_process
from .browser import KIT_HEAD

PROBE = Path(__file__).with_name("picture_probe.py")
TASKS_KEY = "picture_tasks"
BLOCK = re.compile(r"```widget:html[ \t]*\r?\n(.*?)```", re.S)
FIX_ROUNDS = 2
MAX_TOKENS = 16000
THINKING = 3000
TIMEOUT_S = 300
PROBE_TIMEOUT_S = 60          # one browser check of a picture


def extract(text: str) -> tuple[str, str]:
    """(picture fragment, the try line after it). A reply without the fence but with the drawing is the picture
    itself (the job's whole reply is one picture), so it is taken from the first <svg to the last </script>."""
    m = BLOCK.search(text or "")
    if m:
        after = text[m.end():].strip().splitlines()
        return m.group(1).strip(), (after[0].strip() if after else "")
    i, j = (text or "").find("<svg"), (text or "").rfind("</script>")
    if i >= 0 and j > i:
        rest = text[j + len("</script>"):].strip().splitlines()
        return text[i:j + len("</script>")].strip(), (rest[0].strip() if rest else "")
    return "", ""


async def probe(fragment: str) -> dict:
    cfg = settings().browser
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as td:
        body = Path(td) / "picture.html"
        body.write_text(fragment, encoding="utf-8")
        args = json.dumps({"head": str(KIT_HEAD), "body": str(body)})
        proc = None
        try:
            proc = await asyncio.create_subprocess_exec(cfg.python, str(PROBE), args, stdout=asyncio.subprocess.PIPE,
                                                        stderr=asyncio.subprocess.PIPE)
            out, err = await asyncio.wait_for(proc.communicate(), PROBE_TIMEOUT_S)
            return json.loads(out.decode("utf-8", "replace").strip().splitlines()[-1])
        except Exception as e:                       # no browser: the picture goes out unchecked, as before
            return {"problems": [], "error": f"{type(e).__name__}: {e}"[:300]}
        finally:
            # after the timeout or a stopped run the probe (and its headless browser) was left running
            await reap_process(proc)


async def draw(ctx: ToolContext, topic: str, lang: str, plan: str) -> dict:
    from .. import prompts
    question = str(ctx.extra.get("user_task") or "")[:1500]
    user = (f"Student's question: {question}\nLanguage for captions, labels and the try line: "
            f"{'Tamil (Tamil script)' if lang == 'ta' else 'English'}\nTopic: {topic}\nThe teacher's plan: {plan}\n\n"
            "Write the ```widget:html block now, then the one try line.")
    msgs = [{"role": "system", "content": prompts.PICTURE_SYSTEM}, {"role": "user", "content": user}]
    rounds, fragment, try_line, problems, t0 = [], "", "", [], time.time()
    for n in range(FIX_ROUNDS + 1):
        t1 = time.time()
        res = await ctx.llm.chat(msgs, max_tokens=MAX_TOKENS, thinking_budget=THINKING)
        how = "draw"
        if n and fragment:
            # a fix round answers with edits, as Claude's Edit / text-editor str_replace changes a file in place
            # instead of rewriting it (a whole picture is 5-9K tokens, ~35 s); a reply that is a whole block is used as is
            edited = apply_edits(fragment, res.content)
            if edited is not None:
                fragment, how = edited, "edit"
            else:
                new, new_try = extract(res.content)
                if new:
                    fragment, try_line, how = new, new_try or try_line, "rewrite"
        else:
            fragment, try_line = extract(res.content)
        if not fragment:
            problems = ["no ```widget:html block in the reply"]
            chk = {}
        else:
            chk = await probe(fragment)
            problems = chk.get("problems") or []
        rounds.append({"round": n, "how": how, "llm_s": round(res.latency_s, 1), "out_tokens": res.completion_tokens,
                       "check_s": round(time.time() - t1 - res.latency_s, 1), "problems": problems,
                       "check_error": chk.get("error", "")})
        if not problems:
            break
        if not fragment:
            msgs += [{"role": "assistant", "content": res.content},
                     {"role": "user", "content": "There was no ```widget:html block. Send the whole block and the try line."}]
            continue
        msgs += [{"role": "assistant", "content": res.content},
                 {"role": "user", "content": FIX_ASK.format(problems="\n- ".join(problems), block=fragment)}]
    return {"fragment": fragment, "try": try_line, "problems": problems, "rounds": rounds, "s": round(time.time() - t0, 1)}


FIX_ASK = ("A check in a real browser found these problems in the picture:\n- {problems}\n\nThe current block is below. "
           "Fix it with edits, not a rewrite: reply with only a JSON list "
           '[{{"old": "exact text from the block", "new": "replacement"}}, ...]. Each old must appear exactly once in the '
           "block; keep the edits few and small.\n\n```widget:html\n{block}\n```")


def apply_edits(fragment: str, reply: str):
    """Apply a JSON list of {"old", "new"} edits. None when the reply is not such a list or an old text is not found
    exactly once (then the caller looks for a whole block instead)."""
    s = (reply or "").strip()
    m = re.search(r"\[\s*\{.*\}\s*\]", s, re.S)
    if not m:
        return None
    try:
        edits = json.loads(m.group(0))
    except ValueError:
        return None
    out = fragment
    for e in edits if isinstance(edits, list) else []:
        old, new = (e or {}).get("old"), (e or {}).get("new")
        if not isinstance(old, str) or not isinstance(new, str) or not old or out.count(old) != 1:
            return None
        out = out.replace(old, new, 1)
    return out if edits else None


async def _job(ctx: ToolContext, topic: str, lang: str, plan: str) -> dict:
    bus.emit(ctx.session_id, "picture_start", topic=topic)
    try:
        r = await asyncio.wait_for(draw(ctx, topic, lang, plan), TIMEOUT_S)
    except asyncio.TimeoutError:
        r = {"fragment": "", "try": "", "problems": [f"not finished within {TIMEOUT_S} s"], "rounds": [], "s": TIMEOUT_S}
    except Exception as e:
        r = {"fragment": "", "try": "", "problems": [f"{type(e).__name__}: {e}"[:300]], "rounds": [], "s": 0}
    # a picture whose script fails or names missing parts shows nothing useful; layout faults still teach something
    fatal = not r["fragment"] or any(p.startswith(("script error", "the script uses", "no step player", "no <svg"))
                                     for p in r["problems"])
    r["shown"] = not fatal
    if fatal:
        r["text"] = ("\n\n_(The picture could not be drawn this time. Ask again for a picture if you want one.)_"
                     if lang != "ta" else "\n\n_(இந்த முறை படத்தை வரைய முடியவில்லை. படம் வேண்டுமெனில் மீண்டும் கேளுங்கள்.)_")
    else:
        r["text"] = "\n\n```widget:html\n" + r["fragment"] + "\n```\n" + (("\n" + r["try"]) if r["try"] else "")
    bus.emit(ctx.session_id, "picture_done", shown=r["shown"], problems=r["problems"], seconds=r["s"])
    return r


def pending(ctx: ToolContext) -> list:
    return [t for t in ctx.extra.get(TASKS_KEY, []) if not t.done()]


@tool("make_picture", "Draw the interactive picture for a concept doubt in the background: a second model draws a "
      "step player from your plan and checks it in a real browser, and the app shows it under your answer when it is "
      "ready. Call it first, before you write the answer, at most once per answer; then write the explanation and the "
      "real-life example. Do not write picture code yourself. Not for a Lab simulation (write the widget:lab block).",
      {"type": "object", "properties": {
          "topic": {"type": "string", "description": "the concept, in a few words"},
          "lang": {"type": "string", "enum": ["ta", "en"], "description": "ta for a Tamil or Tanglish question, else en"},
          "plan": {"type": "string", "description": "the parts to draw; 3 to 6 steps in order, each one stage with a "
                   "short caption in the user's language; the numbers your answer uses; a slider only if a number "
                   "changes the result"}},
       "required": ["topic", "lang", "plan"]},
      read_only=True, available=lambda: bool(settings().fixes.picture_job and settings().browser.python))
async def make_picture(ctx: ToolContext, topic: str, lang: str = "en", plan: str = "") -> str:
    if ctx.extra.get(TASKS_KEY):
        return "[error] one picture per answer: it is already being drawn. Write the answer now."
    task = asyncio.create_task(_job(ctx, str(topic)[:200], "ta" if lang == "ta" else "en", str(plan)[:3000]))
    ctx.extra[TASKS_KEY] = [task]
    return ("[started] The picture is being drawn and checked in the background; the app adds it under your answer "
            "with its own line on what to try. Now write the answer: the explanation and the real-life example. Do not "
            "write picture code, describe its steps, or say it is missing.")
