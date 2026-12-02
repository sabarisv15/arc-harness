"""VM switch for the Arcnave phone app (Cloud Run function).

Source of the method: Google Cloud's documented pattern "Start and stop Compute Engine instances with
Cloud Run functions" (functions call the Compute Engine API instances.start / instances.stop with the
function's service account). Written here from that documentation.

Least-privilege IAM (SEC-31): bind a custom role containing ONLY
  compute.instances.get, compute.instances.start, compute.instances.stop
on the single target VM (never roles/compute.instanceAdmin.v1).

The phone sends   POST /  {"action": "status" | "start" | "stop" | "auto_stop"}   with header  X-Switch-Key: <key>.
The key is the env var SWITCH_KEY (set from Secret Manager at deploy time; never inside the APK).
Only the one VM named in the env vars can be touched.
"""

from datetime import datetime, timezone
import hmac
import json
import logging
import os
import time

import functions_framework
from google.cloud import compute_v1

PROJECT = os.environ.get("VM_PROJECT", "arcnave-train-5959")
ZONE = os.environ.get("VM_ZONE", "us-central1-c")
NAME = os.environ.get("VM_NAME", "arcnave-train-v4")
# Optional spend-guard auto-shutdown threshold in minutes (used by action="auto_stop" from Cloud Scheduler)
MAX_UPTIME_MINUTES = int(os.environ.get("MAX_UPTIME_MINUTES", "240"))
MIN_KEY_LENGTH = 20

# Simple in-memory per-instance rate limit for failed auth attempts (SEC-32)
_AUTH_FAILS = []
_AUTH_WINDOW_S = 60.0
_AUTH_MAX_FAILS = 15

logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")
_log = logging.getLogger("vm_switch")

_client = None


def _get_client():
    global _client
    if _client is None:
        _client = compute_v1.InstancesClient()
    return _client


def _reply(body, code=200):
    return (
        json.dumps(body),
        code,
        {
            "Content-Type": "application/json",
            "Cache-Control": "no-store",
            "X-Content-Type-Options": "nosniff",
        },
    )


def _record_auth_fail(now):
    cutoff = now - _AUTH_WINDOW_S
    _AUTH_FAILS[:] = [t for t in _AUTH_FAILS if t >= cutoff]
    _AUTH_FAILS.append(now)


def _is_auth_rate_limited(now):
    cutoff = now - _AUTH_WINDOW_S
    _AUTH_FAILS[:] = [t for t in _AUTH_FAILS if t >= cutoff]
    return len(_AUTH_FAILS) >= _AUTH_MAX_FAILS


def _uptime_minutes(last_start_ts):
    if not last_start_ts:
        return None
    try:
        started = datetime.fromisoformat(last_start_ts.replace("Z", "+00:00"))
        delta = datetime.now(timezone.utc) - started.astimezone(timezone.utc)
        return max(0.0, delta.total_seconds() / 60.0)
    except Exception:
        return None


def _state():
    inst = _get_client().get(project=PROJECT, zone=ZONE, instance=NAME)
    ip = None
    for nic in inst.network_interfaces:
        for ac in nic.access_configs:
            if ac.nat_i_p:
                ip = ac.nat_i_p
    uptime_min = _uptime_minutes(getattr(inst, "last_start_timestamp", None))
    return {
        "vm": NAME,
        "zone": ZONE,
        "status": inst.status,
        "ip": ip,
        "machine": inst.machine_type.rsplit("/", 1)[-1],
        "uptime_minutes": round(uptime_min, 1) if uptime_min is not None else None,
    }


@functions_framework.http
def vm_switch(request):
    now = time.monotonic()
    remote = request.headers.get("X-Forwarded-For", request.remote_addr or "unknown").split(",")[0].strip()

    if request.method != "POST":
        return _reply({"error": "POST only"}, 405)

    if _is_auth_rate_limited(now):
        _log.warning("vm_switch rate-limited auth failures from %s", remote)
        return _reply({"error": "too many failed attempts"}, 429)

    key = os.environ.get("SWITCH_KEY", "")
    sent = request.headers.get("X-Switch-Key", "")
    if len(key) < MIN_KEY_LENGTH or not hmac.compare_digest(key.encode("utf-8"), sent.encode("utf-8")):
        _record_auth_fail(now)
        _log.warning("vm_switch rejected unauthorized request from %s", remote)
        return _reply({"error": "bad key"}, 401)

    payload = request.get_json(silent=True)
    if not isinstance(payload, dict):
        return _reply({"error": "invalid json body"}, 400)
    action = str(payload.get("action", "status")).strip()

    try:
        if action == "status":
            _log.info("vm_switch action=status remote=%s", remote)
            return _reply(_state())
        if action == "start":
            st = _state()
            if st["status"] in ("RUNNING", "PROVISIONING", "STAGING"):
                _log.info("vm_switch action=start remote=%s result=already_on", remote)
                return _reply({**st, "note": "already on"})
            _get_client().start(project=PROJECT, zone=ZONE, instance=NAME)
            _log.info("vm_switch action=start remote=%s result=starting", remote)
            return _reply({**_state(), "note": "starting"})
        if action == "stop":
            st = _state()
            if st["status"] in ("TERMINATED", "STOPPING", "STOPPED"):
                _log.info("vm_switch action=stop remote=%s result=already_off", remote)
                return _reply({**st, "note": "already off"})
            _get_client().stop(project=PROJECT, zone=ZONE, instance=NAME)
            _log.info("vm_switch action=stop remote=%s result=stopping", remote)
            return _reply({**_state(), "note": "stopping"})
        if action == "auto_stop":
            # Spend-guard endpoint (AND-03): stop the VM if uptime exceeds MAX_UPTIME_MINUTES
            st = _state()
            uptime = st.get("uptime_minutes")
            if st["status"] == "RUNNING" and uptime is not None and uptime >= MAX_UPTIME_MINUTES:
                _get_client().stop(project=PROJECT, zone=ZONE, instance=NAME)
                _log.info(
                    "vm_switch action=auto_stop remote=%s uptime=%.1f threshold=%d result=stopping",
                    remote, uptime, MAX_UPTIME_MINUTES,
                )
                return _reply({**_state(), "note": f"auto-stopped after {uptime:.0f}m"})
            _log.info("vm_switch action=auto_stop remote=%s status=%s uptime=%s result=noop", remote, st["status"], uptime)
            return _reply({**st, "note": "within uptime limit"})
        return _reply({"error": "unknown action"}, 400)
    except Exception as e:  # zone stockout on SPOT start shows up here; the app shows it as-is
        _log.error("vm_switch action=%s remote=%s error=%s", action, remote, type(e).__name__)
        return _reply({"error": type(e).__name__, "detail": str(e)[:400]}, 502)
