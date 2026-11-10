// Profile picker (class 8-12, subject, medium), remembered per device.
import { t, subjectName } from './i18n.js';
import { storage } from './storage.js';
import { api } from './api.js';

const KEY = 'arcnave.profile.v1';
// One remembered profile per signed-in student (a lab PC is shared); `null` = the single legacy key used by the stub-auth servers.
const keyFor = (userKey) => (userKey ? KEY + '.' + userKey : KEY);

// Fallback list used when GET /v1/profiles is not available. Canonical English names (what the backend filters on).
const DEFAULT_SUBJECTS = {
  junior: ['Mathematics', 'Science', 'Social Science', 'English', 'Tamil'],
  senior: ['Physics', 'Chemistry', 'Mathematics', 'Botany', 'Zoology', 'Computer Science', 'Accountancy', 'Economics',
    'Commerce', 'Business Maths', 'History', 'Political Science', 'English', 'Tamil']
};

export function loadProfile(userKey) {
  const p = storage.getJSON(keyFor(userKey));
  if (!p || ![8, 9, 10, 11, 12].includes(p.cls) || typeof p.subject !== 'string' || !p.subject || !['ta', 'en'].includes(p.medium)) return null;
  return { cls: p.cls, subject: p.subject, medium: p.medium };
}
export function saveProfile(p, userKey) { storage.setJSON(keyFor(userKey), p); }

export class ProfilePicker {
  constructor(root, { apiBase, userId, onDone }) {
    this.root = root; this.apiBase = apiBase; this.userId = userId; this.onDone = onDone;
    this.userKey = null;                         // set after sign-in: profile is remembered per student
    this.catalog = null;                         // [{cls, medium, subjects}] from the backend, when it offers one
    this.state = { cls: 10, subject: '', medium: 'ta' };
    this.classGroup = root.querySelector('#pick-class');
    this.subjectSel = root.querySelector('#pick-subject');
    this.mediumGroup = root.querySelector('#pick-medium');
    this.startBtn = root.querySelector('#pick-start');
    this.build();
    this.fillSubjects();                         // the catalogue (GET /v1/profiles) needs a session: loaded by refreshCatalog() after sign-in
  }

  build() {
    this.classGroup.textContent = '';
    [8, 9, 10, 11, 12].forEach((c) => this.classGroup.appendChild(this.radio('pick-class-name', String(c), String(c), 'cls')));
    this.mediumGroup.textContent = '';
    this.mediumGroup.appendChild(this.radio('pick-medium-name', 'ta', null, 'medium', 'mediumTa'));
    this.mediumGroup.appendChild(this.radio('pick-medium-name', 'en', null, 'medium', 'mediumEn'));
    this.subjectSel.addEventListener('change', () => { this.state.subject = this.subjectSel.value; this.refreshStart(); });
    this.startBtn.addEventListener('click', () => {
      if (!this.state.subject) return;
      const p = { cls: this.state.cls, subject: this.state.subject, medium: this.state.medium };
      if (p.subject === AUTO_SUBJECT) p.subjectApi = this.subjectsFor(p.cls, p.medium)[0] || 'Mathematics';     // see chat.js apiSubject
      saveProfile(p, this.userKey);
      this.onDone(p);
    });
  }

  radio(name, value, label, field, i18nKey) {
    const l = document.createElement('label');
    l.className = 'seg';
    const i = document.createElement('input');
    i.type = 'radio'; i.name = name; i.value = value;
    i.addEventListener('change', () => {
      this.state[field] = field === 'cls' ? Number(value) : value;
      if (field !== 'medium' || true) this.fillSubjects();
    });
    const s = document.createElement('span');
    if (i18nKey) s.setAttribute('data-i18n', i18nKey); else s.textContent = label;
    l.append(i, s);
    return l;
  }

  async loadCatalog() {
    try {
      const j = await api('/v1/profiles', { quiet401: true });
      if (j && Array.isArray(j.profiles)) this.catalog = j.profiles;
    } catch (e) { /* not signed in yet, offline, or endpoint not there: use the built-in list */ }
    this.fillSubjects();
  }

  subjectsFor(cls, medium) {
    if (this.catalog) {
      const hit = this.catalog.find((p) => Number(p.cls) === cls && p.medium === medium);
      if (hit && hit.subjects && hit.subjects.length) return hit.subjects;
    }
    return cls <= 10 ? DEFAULT_SUBJECTS.junior : DEFAULT_SUBJECTS.senior;
  }

  fillSubjects() {
    const list = this.subjectsFor(this.state.cls, this.state.medium);
    if (this.state.subject !== AUTO_SUBJECT && !list.includes(this.state.subject)) this.state.subject = AUTO_SUBJECT;      // default: all subjects
    this.subjectSel.textContent = '';
    const auto = document.createElement('option');
    auto.value = AUTO_SUBJECT; auto.textContent = t('subjectAuto');
    this.subjectSel.appendChild(auto);
    list.forEach((s) => {
      const o = document.createElement('option');
      o.value = s; o.textContent = subjectName(s);
      this.subjectSel.appendChild(o);
    });
    this.subjectSel.value = this.state.subject;
    this.refreshStart();
  }

  refreshStart() { this.startBtn.disabled = !this.state.subject; }

  /** Show with the given profile preselected. */
  show(profile) {
    if (profile) this.state = { ...profile };
    this.classGroup.querySelectorAll('input').forEach((i) => { i.checked = Number(i.value) === this.state.cls; });
    this.mediumGroup.querySelectorAll('input').forEach((i) => { i.checked = i.value === this.state.medium; });
    this.fillSubjects();
  }
  relabel() { this.fillSubjects(); }
  /** Sign-out: forget the previous student's selection and fetch the subject catalogue again for the next one. */
  reset() { this.state = { cls: 10, subject: '', medium: 'ta' }; this.userKey = null; this.catalog = null; }
  /** Called after sign-in (the catalogue needs the session cookie). */
  refreshCatalog() { return this.loadCatalog(); }
}

export const AUTO_SUBJECT = '__auto__';

export function profileLabel(p) {
  const subj = p.subject === AUTO_SUBJECT ? t('subjectAuto') : subjectName(p.subject);
  return `${t('class')} ${p.cls} · ${subj} · ${p.medium === 'ta' ? t('mediumTa') : t('mediumEn')}`;
}
