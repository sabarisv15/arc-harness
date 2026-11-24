// What the app keeps on this computer besides the harness's own data (localStorage, under "arc."): chat titles, pins,
// unread marks, which mode a chat was started in, the folder a chat works in, projects, teammates and preferences.
import { store } from './util.js';

const DEFAULT_PREFS = { theme: 'system', web: false, mode: 'search', effort: 'standard', memory: true, notify: false, awake: false, artView: 'grid', sendNow: false };

export const db = {
  titles: store.get('titles', {}), seen: store.get('seen', {}), pins: store.get('pins', {}), unread: store.get('unread', {}),
  modes: store.get('modes', {}), folders: store.get('folders', {}), archived: store.get('archived', {}),
  projects: store.get('projects', []),        // {id, name, desc, chats: [sid], pinned}
  mates: store.get('mates', []),              // {id, name, instructions, sid, pinned, archived, t}
  folderList: store.get('folderList', []),    // folders picked before: {path, name}
  closed: store.get('closed', {}),            // side bar sections that are folded
  prefs: { ...DEFAULT_PREFS, ...store.get('prefs', {}) },
  save(...keys) { for (const k of keys) store.set(k, this[k]); },
  pref(k, v) { if (v === undefined) return this.prefs[k]; this.prefs[k] = v; store.set('prefs', this.prefs); if (k === 'theme') store.set('theme', v); return v; },
  projectOf(sid) { return this.projects.find((p) => p.chats.includes(sid)) || null; },
  mateOf(sid) { return this.mates.find((m) => m.sid === sid) || null; },
  forget(sid) {
    for (const k of ['titles', 'seen', 'pins', 'unread', 'modes', 'folders', 'archived']) delete this[k][sid];
    for (const p of this.projects) p.chats = p.chats.filter((c) => c !== sid);
    this.save('titles', 'seen', 'pins', 'unread', 'modes', 'folders', 'archived', 'projects');
  },
};

// The skills that come with Arcnave: a readable title and one line taken from each skill's own description.
export const SKILL_INFO = {
  'algorithmic-art': ['Algorithmic art', 'Generative art in code (p5.js) with parameters you can explore', 'spark'],
  'canvas-design': ['Canvas design', 'Posters and visual designs as PNG or PDF', 'image'],
  chart: ['Charts', 'Bar, line, pie and scatter charts from a CSV file', 'rows'],
  'discernment-nudge': ['Discernment', 'Built-in guidance Arcnave follows while it works', 'shield'],
  docx: ['Word documents', 'Create, read and edit Word documents (.docx)', 'note'],
  'frontend-design': ['Interface design', 'Design direction when building or reshaping a user interface', 'layout'],
  'neet-solver': ['NEET solver', 'NEET and Class 11–12 questions and numericals, solved step by step', 'bulb'],
  pdf: ['PDF', 'Read, merge, split, rotate, watermark and create PDF files', 'file'],
  pptx: ['Presentations', 'Create, read and edit PowerPoint decks (.pptx)', 'screen'],
  research: ['Research', 'A cited report drawn from several of your documents', 'telescope'],
  'skill-creator': ['Skill creator', 'Create, improve and test skills', 'wand'],
  'tamil-terms': ['Tamil terms', 'Samacheer Kalvi textbook Tamil terms for science and maths', 'books'],
  'theme-factory': ['Themes', 'Ready-made colour and font themes for slides, documents and pages', 'sun'],
  xlsx: ['Spreadsheets', 'Create, read and edit spreadsheets (.xlsx, .csv)', 'grid'],
};
export const skillTitle = (n) => (SKILL_INFO[n] ? SKILL_INFO[n][0] : n);
export const skillBlurb = (n) => (SKILL_INFO[n] ? SKILL_INFO[n][1] : 'A skill installed on this computer');
export const skillIcon = (n) => (SKILL_INFO[n] ? SKILL_INFO[n][2] : 'spark');

export const newId = (p = 'c') => p + Date.now().toString(36) + Math.random().toString(36).slice(2, 8);
export const EFFORTS = [['light', 'Quick'], ['standard', 'Balanced'], ['high', 'Deep'], ['ultra', 'Max']];
/** The name the app shows for its model, whichever one the harness is set up with. */
export const MODEL_NAME = 'Arc 1';
export const effortName = (e) => (EFFORTS.find((x) => x[0] === e) || EFFORTS[1])[1];

/** The note the app puts in front of a chat's first message for a project or a teammate; taken off again for display. */
export const contextNote = (kind, name, text) => `[${kind} "${name.replace(/["\]\n]/g, ' ')}"${text ? ': ' + text.replace(/\s+/g, ' ').replace(/\]/g, ')').slice(0, 1500) : ''}]\n\n`;
export const stripNote = (t) => String(t || '').replace(/^(?:\[(?:Project|Teammate) "[^"\n]*"[^\]\n]*\]\n\n)+/, '');
