"""Stop hook for unattended GAIA runs: checks the FORM of the final answer before the run may end.

Claude Code hooks (code.claude.com/docs/en/hooks, best-practices "Give Claude a check to run"): "a Stop hook runs your
script whenever Claude tries to end its turn, and sends Claude back to work if the script exits with code 2". The
harness runs Stop hooks the same way (stdin: JSON with last_assistant_message, stop_hook_active, transcript_path;
exit 2 + stderr = the reason the agent gets). The judging step is the docs' prompt-hook pattern (a model answers
{"ok": true} or {"ok": false, "reason": ...}); it is a command hook here because the check needs the user's question,
which a prompt hook's input does not carry: the script reads it from the transcript.

Why (GAIA 2026-11-26, 6 of 33 lost answers; 3 of them lost the same way in run 2): the value was right and the form
was not: "17000" for "how many thousand hours", an address in front of the price, "St. Petersburg" for "without
abbreviations", "100 million" for a number, a sentence for one word, and one reply with no FINAL ANSWER line.

It checks form only, never the value; it blocks at most once per message (stop_hook_active); any failure of its own
lets the run end (exit 0). Config (bench only, make_cloud_config.py):
  hooks: {Stop: [{hooks: [{type: command, command: "python3 ~/gaia_stop_hook.py", timeout: 60}]}]}
"""
import json, os, re, sys, urllib.request

HOOK_MODEL_DEFAULT = "qwen3.8-flash"    # make_cloud_config.py warns when this equals the agent model (GH1-20-200)

RULES = (
    "You check only the FORM of a final answer to a question, never whether its value is right. You cannot look "
    "anything up. The answer passes unless it clearly breaks one of these:\n"
    "1. It gives only what the question asks for: no second item the question did not ask for (for example an "
    "address in front of the price that was asked), no explanation, no sentence where a word or a number is asked.\n"
    "2. It uses the unit or scale the question names: \"how many thousand hours\" wants the number of thousands, "
    "\"in millions\" the number of millions.\n"
    "3. It follows a form the question states in words: \"without abbreviations\", \"first name last name\", \"in "
    "alphabetical order\", \"comma separated\", \"rounded to ...\", \"as an integer\".\n"
    "4. A quantity is written in digits (100000000, not \"100 million\"), with no thousands separators and no unit "
    "or symbol the question did not ask for.\n"
    "Do not ask for more precision, another value, a different item or more items. Whether the answer is the right "
    "one, complete or well sourced is not your concern. If you are not sure, it passes.\n"
    # Anthropic prompting best practices, "Use examples effectively": "Include 3-5 examples for best results", in
    # <example> tags. Invented cases, none taken from the benchmark.
    "<example>\nQuestion: How many thousand tonnes of rice did the region export in 1998? Round to the nearest 1000 "
    "tonnes.\nFinal answer given: 42000\n{\"ok\": false, \"reason\": \"Rule 2: the question asks how many thousand "
    "tonnes, so the number of thousands is wanted, not the full count.\"}\n</example>\n"
    "<example>\nQuestion: In which city was the treaty signed? Give the city name without abbreviations.\n"
    "Final answer given: Ft. Worth\n{\"ok\": false, \"reason\": \"Rule 3: the question says without abbreviations "
    "and the name is abbreviated.\"}\n</example>\n"
    "<example>\nQuestion: Of the two laptops, find which one cost more in 2019 and tell me its price, with no "
    "commas.\nFinal answer given: Aero 15, 1899\n{\"ok\": false, \"reason\": \"Rule 1: only the price is asked "
    "for; the answer also names the laptop.\"}\n</example>\n"
    "<example>\nQuestion: What is the opening line of the poem the plaque quotes?\nFinal answer given: Shall I "
    "compare thee to a summers day\n{\"ok\": true}\n</example>\n"
    "<example>\nQuestion: How many hours would the trip take? Round to the nearest 1000 hours.\nFinal answer "
    "given: 17000\n{\"ok\": true}\n</example>\n"
    "Reply with only a JSON object: {\"ok\": true} or {\"ok\": false, \"reason\": \"<one sentence: which rule and "
    "what form is wanted, without proposing a value>\"}."
)


def question_of(transcript_path):
    with open(transcript_path, encoding="utf-8", errors="replace") as f:
        for line in f:
            try:
                e = json.loads(line)
            except ValueError:
                continue
            if e.get("kind") == "task":
                q = str(e.get("text") or "")
                q = q.split("Question:", 1)[-1]
                return re.split(r"\n\n\[(?:Today's date|Web is)", q, 1)[0].strip()
    return ""


def final_answer(reply):
    m = re.findall(r"FINAL ANSWER:\s*(.+)", reply or "")
    return m[-1].strip().strip("*").strip() if m else None


def verdict(text):
    a, b = text.find("{"), text.rfind("}")
    if a < 0 or b < a:
        return True, ""
    try:
        v = json.loads(text[a:b + 1])
    except ValueError:
        return True, ""
    return (v.get("ok") is not False), str(v.get("reason") or "")


def judge_messages(question, answer):
    return [{"role": "system", "content": RULES},
            {"role": "user", "content": f"Question:\n{question}\n\nFinal answer given:\n{answer}"}]


def judge_via_harness(question, answer):
    port = os.environ.get("ARCNAVE_PORT", "8900"); token = os.environ.get("ARCNAVE_API_TOKEN", "gaia")
    body = {"arc_model": os.environ.get("GAIA_HOOK_MODEL", HOOK_MODEL_DEFAULT), "max_tokens": 300,
            "messages": judge_messages(question, answer)}
    req = urllib.request.Request(f"http://127.0.0.1:{port}/complete", data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json", "Authorization": f"Bearer {token}", "X-User": "owner"})
    return verdict(json.load(urllib.request.urlopen(req, timeout=45)).get("content") or "")


def main():
    d = json.load(sys.stdin)
    if d.get("stop_hook_active"):
        return 0                       # one round only: the hooks docs' guard against a stop loop
    ans = final_answer(d.get("last_assistant_message"))
    # GH1-20-274 (known negative, empty string): "FINAL ANSWER: " with nothing after it is no answer either; before
    # 2026-11-28 it went to the judge as an empty answer
    if not ans:
        print("Your reply has no final line. End it with exactly one line in this form:\nFINAL ANSWER: [your answer]\n"
              "Use the answer you already found; do not start the work again.", file=sys.stderr)
        return 2
    q = question_of(d.get("transcript_path") or "")
    if not q:
        return 0
    # Three independent judgements, and the answer is sent back only when all three object. Measured on run 3's 164
    # answers (2026-11-26, judge = qwen3.8-flash without thinking): one judgement blocked 1 to 4 of the 131 right
    # answers; three that agree blocked 1 and still caught 3 of the 5 wrong-form answers.
    reason = ""
    for _ in range(3):
        ok, reason = judge_via_harness(q, ans)
        if ok:
            return 0
    print(f"[Answer-form check] {reason}\nKeep the value you found and change only its form. Read the question's "
          "wording once more, then end again with one line: FINAL ANSWER: [your answer]. If the form was already "
          "what the question asks, repeat the same line.", file=sys.stderr)
    return 2


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as e:             # a broken check never keeps a run from ending
        print(f"gaia_stop_hook: {type(e).__name__}: {e}", file=sys.stderr)
        sys.exit(0)
