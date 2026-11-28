#!/bin/bash
# Run ON the GPU VM (owner's OK 2026-11-26: "GPU VM-la relay"). The model server there (container deenarc-flash, not
# ours, not changed) listens on 127.0.0.1:8000 only; the bench VM reaches it over the VPC's internal network through
# this relay on :8001. No firewall rule opens 8001 to the internet (default-allow-internal covers 10.128.0.0/9 only).
# Remove: sudo systemctl disable --now arcnave-fwd; sudo rm /etc/systemd/system/arcnave-fwd.service ~/arcnave_fwd.py
set -e
cat > "$HOME/arcnave_fwd.py" <<'PY'
"""TCP relay 0.0.0.0:8001 -> 127.0.0.1:8000 (Arcnave TB 4.0 run, 2026-11-26). See gpu_relay_setup.sh."""
import asyncio


async def pipe(r, w):
    try:
        while True:
            b = await r.read(65536)
            if not b:
                break
            w.write(b)
            await w.drain()
    except Exception:
        pass
    finally:
        try:
            w.close()
        except Exception:
            pass


async def handle(cr, cw):
    try:
        ur, uw = await asyncio.open_connection("127.0.0.1", 8000)
    except Exception:
        cw.close()
        return
    await asyncio.gather(pipe(cr, uw), pipe(ur, cw))


async def main():
    srv = await asyncio.start_server(handle, "0.0.0.0", 8001, backlog=512)
    async with srv:
        await srv.serve_forever()

asyncio.run(main())
PY
sudo tee /etc/systemd/system/arcnave-fwd.service > /dev/null <<UNIT
[Unit]
Description=Arcnave TB run: relay :8001 to the local model server :8000
After=network-online.target
[Service]
User=$USER
ExecStart=/usr/bin/python3 $HOME/arcnave_fwd.py
Restart=always
RestartSec=3
[Install]
WantedBy=multi-user.target
UNIT
sudo systemctl daemon-reload
sudo systemctl enable --now arcnave-fwd 2>&1 | tail -1
sleep 2
systemctl is-active arcnave-fwd
sudo ss -ltn | grep -E ':8001 ' | cut -c1-80
curl -s -m 6 -o /dev/null -w 'local relay http %{http_code}\n' http://127.0.0.1:8001/v1/models
