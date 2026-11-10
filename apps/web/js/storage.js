// localStorage wrapped in try/catch (private windows, blocked storage, quota). Falls back to memory for the session.
const mem = new Map();

export const storage = {
  get(key) {
    try { const v = window.localStorage.getItem(key); if (v !== null) return v; } catch (e) { /* blocked */ }
    return mem.has(key) ? mem.get(key) : null;
  },
  set(key, value) {
    mem.set(key, String(value));
    try { window.localStorage.setItem(key, String(value)); } catch (e) { /* blocked or full */ }
  },
  remove(key) {
    mem.delete(key);
    try { window.localStorage.removeItem(key); } catch (e) { /* blocked */ }
  },
  getJSON(key) {
    const raw = this.get(key);
    if (raw == null) return null;
    try { return JSON.parse(raw); } catch (e) { return null; }
  },
  setJSON(key, value) { this.set(key, JSON.stringify(value)); }
};
