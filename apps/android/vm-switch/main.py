"""VM switch for the Arcnave phone app (Cloud Run function).

Source of the method: Google Cloud's documented pattern "Start and stop Compute Engine instances with
Cloud Run functions" (functions call the Compute Engine API instances.start / instances.stop with the
function's service account). Written here from that documentation.

The phone sends   POST /  {"action": "status" | "start" | "stop"}   with header  X-Switch-Key: <key>.
The key is the env var SWITCH_KEY (set from Secret Manager at deploy time; never inside the APK).
Only the one VM named in the env vars can be touched.
"""

import hmac
import json
import os

import functions_framework
from google.cloud import compute_v1

PROJECT = os.environ.get("VM_PROJECT", "arcnave-train-5959")
ZONE = os.environ.get("VM_ZONE", "us-central1-c")
NAME = os.environ.get("VM_NAME", "arcnave-train-v4")

_client = compute_v1.InstancesClient()


def _reply(body, code=200):
    return (json.dumps(body), code, {"Content-Type": "application/json", "Cache-Control": "no-store"})


def _state():
    inst = _client.get(project=PROJECT, zone=ZONE, instance=NAME)
    ip = None
    for nic in inst.network_interfaces:
        for ac in nic.access_configs:
            if ac.nat_i_p:
                ip = ac.nat_i_p
    return {"vm": NAME, "zone": ZONE, "status": inst.status, "ip": ip,
            "machine": inst.machine_type.rsplit("/", 1)[-1]}


@functions_framework.http
def vm_switch(request):
    key = os.environ.get("SWITCH_KEY", "")
    sent = request.headers.get("X-Switch-Key", "")
    if not key or not hmac.compare_digest(key.encode(), sent.encode()):
        return _reply({"error": "bad key"}, 401)
    if request.method != "POST":
        return _reply({"error": "POST only"}, 405)
    action = (request.get_json(silent=True) or {}).get("action", "status")
    try:
        if action == "status":
            return _reply(_state())
        if action == "start":
            st = _state()
            if st["status"] in ("RUNNING", "PROVISIONING", "STAGING"):
                return _reply({**st, "note": "already on"})
            _client.start(project=PROJECT, zone=ZONE, instance=NAME)  # returns an operation; the app polls status
            return _reply({**_state(), "note": "starting"})
        if action == "stop":
            st = _state()
            if st["status"] in ("TERMINATED", "STOPPING", "STOPPED"):
                return _reply({**st, "note": "already off"})
            _client.stop(project=PROJECT, zone=ZONE, instance=NAME)
            return _reply({**_state(), "note": "stopping"})
        return _reply({"error": "unknown action"}, 400)
    except Exception as e:  # zone stockout on SPOT start shows up here; the app shows it as-is
        return _reply({"error": type(e).__name__, "detail": str(e)[:400]}, 502)
