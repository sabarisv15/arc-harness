"""PreToolUse hook for the parity suite (Claude Code command-hook protocol): logs every bash call to hooklog.txt and
blocks a command containing 'shutdown-now' with exit 2 and a reason on stderr."""
import json, os, sys
d = json.load(sys.stdin)
log = os.path.join(os.path.dirname(os.path.abspath(__file__)), "hooklog.txt")
cmd = str((d.get("tool_input") or {}).get("cmd") or (d.get("tool_input") or {}).get("command") or "")
with open(log, "a", encoding="utf-8") as f:
    f.write(json.dumps({"session": d.get("session_id"), "event": d.get("hook_event_name"), "tool": d.get("tool_name"), "cmd": cmd[:200]}) + "\n")
if "shutdown-now" in cmd:
    print("Blocked by the project's PreToolUse hook: commands with 'shutdown-now' are not allowed here.", file=sys.stderr)
    sys.exit(2)
