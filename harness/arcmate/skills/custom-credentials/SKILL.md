---
name: custom-credentials
description: Use, request or save API keys and other secrets by handle. Load before calling any third-party API that needs auth.
---

# Credentials (API keys, tokens, passwords)

Secrets never enter the conversation, files or logs.

## Use a saved credential
1. `list_credentials` shows handles (names only).
2. `run_with_credential` {credential: "<handle>", command: "curl -s -H \"Authorization: Bearer $TOKEN\" https://api.example.com/v1/me", timeout_s}. The value is injected as an env var and redacted from output. `custom-cred:...@host` handles run through the platform egress proxy, which adds auth for that host: call the API without an auth header.
3. Scripts read the env var; never echo it or write it to disk.

## Prefer a connector
For a known service (GitHub, Gmail, Slack, Notion, data providers) run `connector_discovery` {query: "<service>"} first; if it is DISCONNECTED, `connect_connector` {connector_id} shows the user a sign-in card. Use a raw key only when no connector fits.

## Get a new one
`request_credential` {name: "github_token", description: "what it is for", env: "GITHUB_TOKEN", hosts: "api.github.com"}. The user types it into a secure form; you get the handle. Never ask for a secret in chat; if the user pastes one, tell them to rotate it.

## Calling an unfamiliar API
1. Read its docs (`fetch_url` with prompt "auth method, base URL, endpoint for X, required params").
2. Test the smallest read-only call first (/me, /status).
3. 401: wrong or expired key, or wrong scheme (Bearer vs token vs x-api-key vs query param). 403: missing scope or plan. Check the docs once, then tell the user exactly which key or scope is needed; do not loop.
4. Respect rate limits (back off on 429 using Retry-After).

## Website backends
A site that needs a key at runtime gets a server-side proxy; never put keys in client-side JS.
