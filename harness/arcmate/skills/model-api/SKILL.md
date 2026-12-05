---
name: model-api
description: Choose models and per-agent overrides. Load when the user asks which models exist or to run a helper on another model.
---

# Models

- `list_models` shows configured endpoints with capability flags and prices.
- `spawn_agent` accepts `model` and `effort` overrides per helper.
- Spend caps per model and per session are enforced by the gateway; check `budget` (and `budget_set_cap` to change a cap).
