// Interactive connectors (MCP Apps) in the chat, 2026-11-28 parity pass. Claude Help "Interactive connectors"
// (ha-13454812.txt): a connector's live app shows as an inline card or full screen, in a sandboxed iframe with a strict
// CSP, talking to the host over JSON-RPC. Host side of the MCP Apps spec (modelcontextprotocol/ext-apps,
// specification/2026-01-26/apps.mdx, SEP-1865), as the harness worker read it:
//   view -> host: ui/initialize (or initialize), ui/notifications/initialized, tools/call (this server's app tools only,
//   through the bridge and the harness's permission rules), ui/message, ui/open-link, ui/request-display-mode,
//   ui/update-model-context, ui/notifications/size-changed, notifications/message, ping
//   host -> view: ui/notifications/tool-input, ui/notifications/tool-result (after "initialized"),
//   ui/notifications/host-context-changed (theme), ui/resource-teardown.
// The frame is sandbox="allow-scripts" (an opaque origin, no access to this app), with the spec's default CSP plus only
// the domains the resource declares.
import { el, iconBtn, toast, safeHttpUrl } from './util.js';
import { icon } from './icons.js';
import { api } from './api.js';

const okDomain = (d) => typeof d === 'string' && /^(https:\/\/|wss:\/\/)[A-Za-z0-9.*-]+(:\d+)?$/.test(d) && d.length <= 255;
function appCsp(csp = {}) {
  const list = (k) => (Array.isArray(csp[k]) ? csp[k].filter(okDomain) : []).join(' ');
  const res = list('resourceDomains'), con = list('connectDomains'), fr = list('frameDomains'), base = list('baseUriDomains');
  return "default-src 'none'; " +
    `script-src 'unsafe-inline' ${res}; style-src 'unsafe-inline' ${res}; img-src data: blob: ${res}; font-src data: ${res}; ` +
    `media-src data: blob: ${res}; connect-src ${con || "'none'"}; frame-src ${fr || "'none'"}; base-uri ${base || "'none'"}; object-src 'none'; webrtc 'block'`;
}

function srcdocWithCsp(html, csp) {
  const meta = `<meta http-equiv="Content-Security-Policy" content="${appCsp(csp).replace(/"/g, '&quot;')}">`;
  const m = /^﻿?\s*<!doctype[^>]*>/i.exec(html);
  return m ? m[0] + meta + html.slice(m[0].length) : meta + html;
}

/** Draw one app (the bridge's `mcp_app` event) into `box`. ctx: { threadId, onMessage(text) }. Returns dispose(). */
export function renderMcpApp(box, app, ctx) {
  const wrap = el('div', 'mcp-app-wrap');
  const head = el('div', 'mcp-app-head');
  head.append(icon('plug', { size: 14 }), el('span', '', `${app.server} · ${app.tool_remote || app.tool}`));
  const fs = iconBtn('maximize', 'Full screen', { size: 15 });
  fs.addEventListener('click', () => { if (document.fullscreenElement === wrap) document.exitFullscreen(); else wrap.requestFullscreen().catch(() => {}); });
  head.appendChild(fs);
  const frame = el('iframe', 'mcp-app');
  frame.setAttribute('sandbox', 'allow-scripts');
  frame.setAttribute('referrerpolicy', 'no-referrer');
  frame.title = `${app.server} app`;
  frame.style.height = '360px';
  wrap.append(head, frame);
  box.appendChild(wrap);
  let ready = false, lastSend = 0;
  const post = (msg) => { try { frame.contentWindow.postMessage({ jsonrpc: '2.0', ...msg }, '*'); } catch { /* gone */ } };
  const result = (id, r) => post({ id, result: r });
  const error = (id, code, message) => post({ id, error: { code, message } });
  const theme = () => (document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light');
  const onMsg = async (e) => {
    if (!frame.isConnected) { removeEventListener('message', onMsg); return; }
    if (e.source !== frame.contentWindow) return;
    const m = e.data;
    if (!m || m.jsonrpc !== '2.0' || typeof m.method !== 'string') return;
    const id = m.id, p = m.params && typeof m.params === 'object' ? m.params : {};
    switch (m.method) {
      case 'ui/initialize': case 'initialize':
        result(id, { protocolVersion: p.protocolVersion || '2026-01-26',
          hostInfo: { name: 'Arcnave', version: '1' },
          hostCapabilities: { openLinks: {}, serverTools: {}, logging: {}, sandbox: { permissions: {}, csp: app.csp || {} } },
          hostContext: { theme: theme(), displayMode: 'inline', availableDisplayModes: ['inline', 'fullscreen'], locale: navigator.language,
            timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone, platform: 'desktop',
            toolInfo: { tool: { name: app.tool_remote || app.tool } } } });
        return;
      case 'ui/notifications/initialized': case 'notifications/initialized':
        if (ready) return;
        ready = true;
        post({ method: 'ui/notifications/tool-input', params: { arguments: app.tool_input || {} } });
        if (app.tool_result) post({ method: 'ui/notifications/tool-result', params: app.tool_result });
        return;
      case 'ping': result(id, {}); return;
      case 'ui/notifications/size-changed':
        if (typeof p.height === 'number' && isFinite(p.height)) frame.style.height = Math.max(80, Math.min(1600, Math.ceil(p.height))) + 'px';
        return;
      case 'notifications/message': console.info(`[${app.server} app]`, p.data ?? p); return;
      case 'tools/call': {
        if (typeof p.name !== 'string') { error(id, -32602, 'name is required'); return; }
        try {
          const r = await api(`/api/threads/${encodeURIComponent(ctx.threadId)}/mcp-call`, { method: 'POST', body: { server: app.server, tool: p.name, arguments: p.arguments || {} } });
          result(id, r);
        } catch (er) { error(id, -32000, er.message || 'Refused'); }
        return;
      }
      case 'ui/message': {
        if (navigator.userActivation && !navigator.userActivation.isActive) { error(id, -32000, 'User interaction required'); return; }
        const text = p.content && p.content.type === 'text' ? String(p.content.text || '') : '';
        // the user's own message box gets it; it is sent at most once every 4 s and never while an answer is running
        if (!text.trim() || Date.now() - lastSend < 4000) { error(id, -32000, 'Not sent'); return; }
        lastSend = Date.now();
        ctx.onMessage(text.slice(0, 4000));
        result(id, {});
        return;
      }
      case 'ui/open-link': {
        if (navigator.userActivation && !navigator.userActivation.isActive) { error(id, -32000, 'User interaction required'); return; }
        const url = safeHttpUrl(p.url);
        if (!url) { error(id, -32000, 'Only web links can be opened'); return; }
        window.open(url, '_blank', 'noopener,noreferrer');   // the desktop app opens it outside (or in the pane, per Settings)
        result(id, {});
        return;
      }
      case 'ui/request-display-mode':
        if (p.mode === 'fullscreen') { wrap.requestFullscreen().catch(() => {}); result(id, { mode: 'fullscreen' }); }
        else { if (document.fullscreenElement === wrap) document.exitFullscreen(); result(id, { mode: 'inline' }); }
        return;
      case 'ui/update-model-context': result(id, {}); return;
      case 'resources/read': error(id, -32601, 'Not supported by this host'); return;
      default: if (id != null) error(id, -32601, `Unknown method ${m.method}`);
    }
  };
  addEventListener('message', onMsg);
  const mo = new MutationObserver(() => { if (ready) post({ method: 'ui/notifications/host-context-changed', params: { theme: theme() } }); });
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  frame.srcdoc = srcdocWithCsp(app.html, app.csp);
  // 2026-11-28 audit: the caller ends the app with this (MCP Apps spec: the host sends ui/resource-teardown before it
  // removes the view; MDN MutationObserver.disconnect, removeEventListener). Was: the observer was never disconnected.
  let gone = false;
  return () => {
    if (gone) return;
    gone = true;
    if (ready) post({ id: `teardown-${Date.now()}`, method: 'ui/resource-teardown', params: {} });
    mo.disconnect();
    removeEventListener('message', onMsg);
  };
}

export { toast };
