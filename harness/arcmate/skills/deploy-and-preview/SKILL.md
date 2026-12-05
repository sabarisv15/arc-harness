---
name: deploy-and-preview
description: Publish websites and backend apps with versions, rollback and secrets; preview dev servers; checkpoint and roll back workspace files. Load before deploying or running a server.
---

# Deploy and preview

- `site_deploy action=deploy name dir`: static if dir has index.html and no server; app if it has a start command (auto-detected: package.json start, app.py/main.py, Procfile) or `cmd` is given. Apps must listen on `$PORT` (127.0.0.1) and honour `$BASE_PATH`.
- Secrets: `site_deploy action=set_secret name key value|from_env|from_file`; they become env vars on the next deploy/restart and are never shown. Do not hard-code keys in files.
- Every deploy is a new version with its own preview URL (`/sites/<name>/vN/`); a failed app version leaves the previous one serving. `rollback version=N` switches back.
- Verify with the `check` field in the deploy result or `site_status action=check path=...`; your bash sandbox cannot reach the host's URLs.
- Dev servers: `port_expose action=serve cmd dir` runs on the host with `$PORT` and returns a preview URL; `unexpose` stops it.
- Before risky bulk edits: `workspace_snapshot action=create label`; `diff id`, `restore id` (makes an undo snapshot first).
