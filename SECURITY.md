# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in Arc Harness (including the Rust harness, Python bridge, safety layer, Desktop Electron shell, Chrome extension, Android shell, or Cloud Run VM switch), please report it privately rather than opening a public issue.

- **Contact:** Use GitHub Private Vulnerability Reporting (Security Advisories) on this repository, or email the repository maintainers directly.
- **What to include:** A clear description of the issue, affected component(s) and commit SHA, reproduction steps or proof of concept, and suggested mitigation if known.
- **Response target:** We aim to acknowledge reports within 72 hours and provide a remediation plan or status update within 7 days.

## Supported Versions

Security fixes are applied to the active development branch (`main`) and current release builds.

## Security Architecture & Boundaries

- **Desktop App (`apps/desktop/`):** Runs with `contextIsolation: true`, `nodeIntegration: false`, and `sandbox: true` on all renderer windows. External links are restricted to `http:`, `https:`, and `mailto:` and opened via the OS browser. Browser-agent scripts run in an isolated world (`AGENT_WORLD`) rather than the page's main world, and local session tokens are stored with owner-only (`0600`) permissions.
- **Chrome Extension (`apps/chrome-extension/`):** Connects only to loopback WebSocket endpoints (`ws://127.0.0.1` / `ws://localhost`) and enforces explicit user approval before allowing page inspection or interaction.
- **Android Shell (`apps/android/`):** Bundles static web assets via `WebViewAssetLoader` over HTTPS with strict CSP headers, restricts `WebMessageListener` to the configured app origin, blocks `data:` main-frame navigations, restricts downloads to the configured server host, disables HTTP redirects on VM switch calls so `X-Switch-Key` cannot leak, and gates `SwitchKeyReceiver` to debug builds only.
- **VM Switch (`apps/android/vm-switch/`):** Uses constant-time key verification (`hmac.compare_digest`), rate limits failed authentication attempts, logs audit events without secrets, and requires a least-privilege custom IAM role (`compute.instances.get`, `compute.instances.start`, `compute.instances.stop`) scoped to a single Compute Engine instance.
