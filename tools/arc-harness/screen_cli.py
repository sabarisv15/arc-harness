"""The safety screen as a command, for the Rust API (src/screen.rs, ARCNAVE_SCREEN_CMD).

Reads one message from stdin (UTF-8), runs the reviewed screen of D:\\arcnave\\safety (arcnave.safety.screen_input: rules
and lexicons only, no model, no logging), and writes one JSON object to stdout, ASCII only:
  {"blocks": bool, "action": str, "category": str, "reply": str, "sensitive": bool, "footer": str}
The same calls the Python bridge makes (bridge/harness_bridge.py Run.play): reply_text for a blocking decision,
sensitive_footer for an allowed message on a sensitive topic. Any error exits non-zero and the API refuses the message.

  ARCNAVE_SAFETY_PATH   folder that holds arcnave/safety   [D:\\arcnave\\safety]
"""
import json
import os
import sys
from pathlib import Path

MAX_STDIN_BYTES = 1024 * 1024  # 1 MiB cap (PY-05)

_REPO_SAFETY = (Path(__file__).resolve().parents[2] / "safety").resolve()


def _resolve_safety_path() -> Path:
    env_p = os.environ.get("ARCNAVE_SAFETY_PATH", "").strip()
    if env_p:
        cand = Path(env_p).resolve()
        if (cand / "arcnave" / "safety" / "__init__.py").is_file():
            return cand
    return _REPO_SAFETY


sys.path.insert(0, str(_resolve_safety_path()))
from arcnave.safety import reply_text, screen_input, screen_output, sensitive_footer  # noqa: E402


def main() -> None:
    raw = sys.stdin.buffer.read(MAX_STDIN_BYTES + 1)
    if len(raw) > MAX_STDIN_BYTES:
        sys.stderr.write("input exceeds 1 MiB safety screen limit\n")
        sys.exit(2)
    text = raw.decode("utf-8", "replace")
    if len(sys.argv) > 1 and sys.argv[1] == "--output":
        od = screen_output(text)
        out = {
            "blocks": not od.ok,
            "action": od.action.value,
            "reason": od.reason,
            "reply": reply_text(od) if not od.ok else "",
        }
        sys.stdout.write(json.dumps(out))
        return
    d = screen_input(text)
    blocks = d.blocks_model() if callable(d.blocks_model) else d.blocks_model
    out = {
        "blocks": bool(blocks),
        "action": d.action.value,
        "category": d.category.value if d.category else "",
        "reply": reply_text(d) if blocks else "",
        "sensitive": bool(d.sensitive),
        "footer": sensitive_footer(d) if (d.sensitive and not blocks) else "",
    }
    sys.stdout.write(json.dumps(out))      # ensure_ascii: the caller's pipe decoding cannot change the text


if __name__ == "__main__":
    main()
