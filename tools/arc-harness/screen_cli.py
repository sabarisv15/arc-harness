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

sys.path.insert(0, os.environ.get("ARCNAVE_SAFETY_PATH") or r"D:\arcnave\safety")
from arcnave.safety import reply_text, screen_input, sensitive_footer  # noqa: E402


def main() -> None:
    text = sys.stdin.buffer.read().decode("utf-8", "replace")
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
