---
name: custom-credentials
description: Use, request or save API keys and other secrets by handle. Load before calling any third-party API that needs auth.
---

# Credentials

- Secrets never enter your context. You see only handles (`list_credentials`).
- Missing key: `request_credential` (name, description, env) opens a secure form for the user; continue when it is saved.
- Use: `run_with_credential` with `credential` (handle name) and `command`; the value is exported as the handle's env var, is injected at execution time and redacted from output.
- Platform handles (`custom-cred:...`) work the same way.
