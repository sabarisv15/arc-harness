// All user-facing strings live here (English + Tamil). No other file contains UI text.
// Persona rule: ArcNave is "the school's library" - never call it a tutor/teacher in UI text.
import { storage } from './storage.js';
import { AUTH_STRINGS, VERIFY_LABELS } from './strings-auth.js';

export const STRINGS = {
  en: {
    appName: 'ArcNave',
    tagline: "Your school's super-intelligence library",
    uiLang: 'தமிழ்',                       // label of the button that switches TO the other language
    uiLangLabel: 'Switch to Tamil',
    pickerTitle: 'Set up your library',
    pickerHelp: 'Choose your class, subject and medium. ArcNave answers from your own textbook.',
    class: 'Class',
    subject: 'Subject',
    medium: 'Medium',
    mediumTa: 'தமிழ்',
    mediumEn: 'English',
    start: 'Start',
    cancel: 'Back to chat',
    change: 'Change class or subject',
    newChat: 'New chat',
    loadingSubjects: 'Loading subjects…',
    emptyTitle: 'Ask ArcNave anything from your textbook',
    emptyHelp: 'Type a question, or try one of these:',
    suggestions: ['Why do we fall forward when a bus brakes suddenly?', 'What is photosynthesis?', 'bus brake potta yen munnadi saayrom?'],
    placeholder: 'Ask a question…',
    // ARCNAVE: raw chat mode (ARCNAVE_CHAT_MODE=raw): the answer model alone, a plain chat screen
    rawTitle: 'What can I help with?',
    rawHelp: 'Raw model test · no textbook search, no checks. Answers are not from your textbook and can be wrong.',
    rawPlaceholder: 'Message the model…',
    rawThink: 'Thinking',
    rawThinkHint: 'Qwen thinks before it answers. Slower.',
    rawHint: 'Raw model test. Not from your textbook: check important facts.',
    send: 'Send',
    stop: 'Stop',
    attachPhoto: 'Add a photo',
    attachDoc: 'Add a PDF or document',
    removeAttachment: 'Remove attachment',
    attachTooBig: 'This file is too big.',
    attachNotReady: 'Photo and document upload is not ready yet. Your question will be sent without the attachment.',
    attachNotSent: 'Attachment not sent (not ready yet)',
    hard: 'Hard question',
    hardHint: 'ArcNave thinks for longer. Slower, better for maths and multi-step problems.',
    you: 'You',
    statusSearching: 'Looking through your textbook…',
    statusQueue: 'You are number {n} in line. Your answer will start soon.',
    statusThinking: 'Thinking it through…',
    statusWriting: 'Writing the answer…',
    statusDrawing: 'Preparing a diagram…',
    statusThinkingLong: 'Thinking it through… hard questions can take a minute or two.',
    statusReconnecting: 'The connection broke. Reconnecting…',
    stopped: 'Stopped',
    cutOff: 'The answer stopped because it was long. Ask ArcNave to continue.',
    widgetStripped: 'A diagram could not be shown for this answer.',
    coverageLow: 'Only a partial match was found in your textbook. Please check with your teacher.',
    abstainTitle: 'Not found in your textbook',
    sources: 'From your textbook',
    pageOpen: 'Open the textbook page: {label}',
    pageClose: 'Close the page',
    pageImageAlt: 'Textbook page, {label}',
    pagePassage: 'The cited part of this page',
    retry: 'Try again',
    retryIn: 'Try again in {s} s',
    retryNormal: 'Ask as a normal question',
    partialKept: 'The part received so far is shown above.',
    cutShort: 'The answer was cut short because of a problem. The part that arrived is saved above.',
    degraded: "ArcNave's answering model is not available right now. This is not a written answer: it is the most relevant part of your textbook. Please try again in a few minutes.",
    hardLimitNote: "You have used today's limit of hard questions. Normal questions still work. This opens again tomorrow.",
    online: 'Connected',
    errors: {
      MODEL_WARMING: 'ArcNave is starting up. Please try again in a minute.',
      BUSY: 'ArcNave is busy right now. Please try again shortly.',
      TIMEOUT: 'ArcNave took too long to answer. Please try again.',
      BAD_OUTPUT: 'Sorry, that answer did not come out right. Please ask again.',
      MODEL_MISMATCH: 'There is a problem on the ArcNave server. Please tell your teacher.',
      UPSTREAM_ERROR: 'There is a problem on the ArcNave server. Please tell your teacher.',
      RATE_LIMITED: 'You are asking very fast. Please wait a moment.',
      INVALID_REQUEST: 'This question cannot be sent. Check that it is not empty or too long.',
      FORBIDDEN: 'You do not have permission for this. Please ask your teacher.',
      INTERNAL: 'Something went wrong. Please try again.',
      UNAUTHENTICATED: 'Please sign in again, or ask your teacher for help.',
      NOT_FOUND: 'ArcNave could not find that chat any more. Try again to start a new one.',
      CONFLICT: 'That request clashed with an earlier one. Please send your question again.',
      MAINTENANCE: 'ArcNave is being updated right now. Please try again in a little while.',
      MODEL_DOWN: "ArcNave's answering model is not available right now. Please try again later.",
      HARD_LIMIT: "You have used today's limit of hard questions. Ask it as a normal question, or come back tomorrow.",
      NETWORK: 'Cannot reach ArcNave. Check your school Wi-Fi and try again.',
      CONNECTION_LOST: 'The connection broke before the answer was finished.'
    },
    unavailable: 'Diagram unavailable'
  },

  ta: {
    appName: 'ArcNave',
    tagline: 'உங்கள் பள்ளியின் அறிவு நூலகம்',
    uiLang: 'English',
    uiLangLabel: 'ஆங்கிலத்துக்கு மாறு',
    pickerTitle: 'உங்கள் நூலகத்தை அமைக்கவும்',
    pickerHelp: 'வகுப்பு, பாடம், பயிற்றுமொழியைத் தேர்ந்தெடுங்கள். உங்கள் பாடநூலிலிருந்தே ArcNave பதில் சொல்லும்.',
    class: 'வகுப்பு',
    subject: 'பாடம்',
    medium: 'பயிற்றுமொழி',
    mediumTa: 'தமிழ்',
    mediumEn: 'English',
    start: 'தொடங்கு',
    cancel: 'உரையாடலுக்குத் திரும்பு',
    change: 'வகுப்பு / பாடத்தை மாற்று',
    newChat: 'புதிய உரையாடல்',
    loadingSubjects: 'பாடங்கள் ஏற்றப்படுகின்றன…',
    emptyTitle: 'உங்கள் பாடநூலிலிருந்து எதை வேண்டுமானாலும் ArcNave-இடம் கேளுங்கள்',
    emptyHelp: 'கேள்வியை எழுதுங்கள், அல்லது இவற்றில் ஒன்றை முயலுங்கள்:',
    suggestions: ['பேருந்து திடீரென நின்றால் நாம் ஏன் முன்னே சாய்கிறோம்?', 'ஒளிச்சேர்க்கை என்றால் என்ன?', 'bus brake potta yen munnadi saayrom?'],
    placeholder: 'கேள்வியை எழுதுங்கள்…',
    rawTitle: 'உங்களுக்கு என்ன உதவி வேண்டும்?',
    rawHelp: 'மாடல் மட்டும் சோதனை · பாடநூல் தேடல் இல்லை, சரிபார்ப்பு இல்லை. பதில்கள் பாடநூலில் இருந்து அல்ல, தவறாகவும் இருக்கலாம்.',
    rawPlaceholder: 'மாடலுக்கு எழுதுங்கள்…',
    rawThink: 'சிந்தனை',
    rawThinkHint: 'பதிலுக்கு முன் Qwen சிந்திக்கும். மெதுவாக இருக்கும்.',
    rawHint: 'மாடல் மட்டும் சோதனை. பாடநூலில் இருந்து அல்ல: முக்கிய தகவல்களைச் சரிபாருங்கள்.',
    send: 'அனுப்பு',
    stop: 'நிறுத்து',
    attachPhoto: 'படம் சேர்',
    attachDoc: 'PDF / ஆவணம் சேர்',
    removeAttachment: 'இணைப்பை நீக்கு',
    attachTooBig: 'இந்தக் கோப்பு மிகப் பெரியது.',
    attachNotReady: 'படம் / ஆவணப் பதிவேற்றம் இன்னும் தயாராகவில்லை. இணைப்பு இல்லாமல் உங்கள் கேள்வி அனுப்பப்படும்.',
    attachNotSent: 'இணைப்பு அனுப்பப்படவில்லை (இன்னும் தயாராகவில்லை)',
    hard: 'கடினமான கேள்வி',
    hardHint: 'ArcNave அதிக நேரம் சிந்திக்கும். மெதுவாக வரும்; கணக்குகளுக்கும் பல படிகள் உள்ள கேள்விகளுக்கும் நல்லது.',
    you: 'நீங்கள்',
    statusSearching: 'உங்கள் பாடநூலில் தேடுகிறேன்…',
    statusQueue: 'வரிசையில் நீங்கள் {n}-வது. விரைவில் பதில் தொடங்கும்.',
    statusThinking: 'யோசித்துக்கொண்டிருக்கிறேன்…',
    statusWriting: 'பதிலை எழுதுகிறேன்…',
    statusDrawing: 'படம் தயாராகிறது…',
    statusThinkingLong: 'யோசித்துக்கொண்டிருக்கிறேன்… கடினமான கேள்விகளுக்கு ஒன்றிரண்டு நிமிடம் ஆகலாம்.',
    statusReconnecting: 'இணைப்பு துண்டிக்கப்பட்டது. மீண்டும் இணைக்கிறேன்…',
    stopped: 'நிறுத்தப்பட்டது',
    cutOff: 'பதில் நீளமாக இருந்ததால் பாதியில் நின்றுவிட்டது. தொடரச் சொல்லுங்கள்.',
    widgetStripped: 'இந்தப் பதிலுக்கான படத்தைக் காட்ட முடியவில்லை.',
    coverageLow: 'உங்கள் பாடநூலில் பகுதியளவே பொருந்தும் தகவல் கிடைத்தது. ஆசிரியரிடம் சரிபார்த்துக் கொள்ளுங்கள்.',
    abstainTitle: 'பாடநூலில் கிடைக்கவில்லை',
    sources: 'பாடநூலிலிருந்து',
    pageOpen: 'பாடநூல் பக்கத்தைத் திற: {label}',
    pageClose: 'பக்கத்தை மூடு',
    pageImageAlt: 'பாடநூல் பக்கம், {label}',
    pagePassage: 'இந்தப் பக்கத்தில் மேற்கோள் காட்டப்பட்ட பகுதி',
    retry: 'மீண்டும் முயல்',
    retryIn: '{s} வினாடியில் மீண்டும் முயலலாம்',
    retryNormal: 'சாதாரணக் கேள்வியாகக் கேள்',
    partialKept: 'இதுவரை வந்த பகுதி மேலே உள்ளது.',
    cutShort: 'ஒரு சிக்கலால் பதில் பாதியில் நின்றுவிட்டது. வந்த பகுதி மேலே சேமிக்கப்பட்டுள்ளது.',
    degraded: 'ArcNave-இன் பதிலளிக்கும் மாதிரி இப்போது கிடைக்கவில்லை. இது எழுதப்பட்ட பதில் அல்ல; உங்கள் பாடநூலில் மிகவும் பொருத்தமான பகுதி. சில நிமிடங்கள் கழித்து மீண்டும் முயலுங்கள்.',
    hardLimitNote: "இன்றைய 'கடினமான கேள்வி' வரம்பை முடித்துவிட்டீர்கள். சாதாரணக் கேள்விகளைத் தொடர்ந்து கேட்கலாம். நாளை மீண்டும் கிடைக்கும்.",
    online: 'இணைந்துள்ளது',
    errors: {
      MODEL_WARMING: 'ArcNave தொடங்கிக்கொண்டிருக்கிறது. ஒரு நிமிடம் கழித்து மீண்டும் முயலுங்கள்.',
      BUSY: 'ArcNave இப்போது மிகவும் பரபரப்பாக உள்ளது. சிறிது நேரம் கழித்து முயலுங்கள்.',
      TIMEOUT: 'பதில் வர அதிக நேரம் ஆனது. மீண்டும் முயலுங்கள்.',
      BAD_OUTPUT: 'மன்னிக்கவும், பதில் சரியாக வரவில்லை. மீண்டும் கேளுங்கள்.',
      MODEL_MISMATCH: 'ArcNave சேவையகத்தில் சிக்கல் உள்ளது. ஆசிரியரிடம் தெரிவியுங்கள்.',
      UPSTREAM_ERROR: 'ArcNave சேவையகத்தில் சிக்கல் உள்ளது. ஆசிரியரிடம் தெரிவியுங்கள்.',
      RATE_LIMITED: 'நீங்கள் மிக வேகமாகக் கேட்கிறீர்கள். சற்றுக் காத்திருங்கள்.',
      INVALID_REQUEST: 'இந்தக் கேள்வியை அனுப்ப முடியவில்லை. காலியாகவோ மிக நீளமாகவோ இல்லை என்பதைச் சரிபாருங்கள்.',
      FORBIDDEN: 'இதற்கு உங்களுக்கு அனுமதி இல்லை. ஆசிரியரிடம் கேளுங்கள்.',
      INTERNAL: 'ஏதோ தவறு நடந்துவிட்டது. மீண்டும் முயலுங்கள்.',
      UNAUTHENTICATED: 'மீண்டும் உள்நுழையுங்கள், அல்லது ஆசிரியரிடம் உதவி கேளுங்கள்.',
      NOT_FOUND: 'அந்த உரையாடலை ArcNave-ஆல் கண்டுபிடிக்க முடியவில்லை. புதிதாகத் தொடங்க மீண்டும் முயலுங்கள்.',
      CONFLICT: 'இந்தக் கோரிக்கை முந்தையதுடன் மோதிவிட்டது. உங்கள் கேள்வியை மீண்டும் அனுப்புங்கள்.',
      MAINTENANCE: 'ArcNave இப்போது புதுப்பிக்கப்படுகிறது. சிறிது நேரம் கழித்து முயலுங்கள்.',
      MODEL_DOWN: 'ArcNave-இன் பதிலளிக்கும் மாதிரி இப்போது கிடைக்கவில்லை. பிறகு முயலுங்கள்.',
      HARD_LIMIT: 'இன்றைய கடினமான கேள்விகளுக்கான வரம்பை முடித்துவிட்டீர்கள். சாதாரணக் கேள்வியாகக் கேளுங்கள், அல்லது நாளை வாருங்கள்.',
      NETWORK: 'ArcNave-ஐ அணுக முடியவில்லை. பள்ளி Wi-Fi இணைப்பைச் சரிபார்த்து மீண்டும் முயலுங்கள்.',
      CONNECTION_LOST: 'பதில் முடிவதற்குள் இணைப்பு துண்டிக்கப்பட்டது.'
    },
    unavailable: 'படம் கிடைக்கவில்லை'
  }
};

// Brand/auth update: login, PIN change, consent, session-expired, menu, attachments, safety texts (js/strings-auth.js) are merged in here.
for (const l of ['en', 'ta']) {
  const { errorsExtra, ...rest } = AUTH_STRINGS[l];
  Object.assign(STRINGS[l], rest);
  Object.assign(STRINGS[l].errors, errorsExtra);
}

// Subject display names. The canonical (English) name is what the backend receives; Tamil is display only.
export const SUBJECT_TA = {
  'Mathematics': 'கணிதம்', 'Science': 'அறிவியல்', 'Social Science': 'சமூக அறிவியல்', 'English': 'ஆங்கிலம்', 'Tamil': 'தமிழ்',
  'Physics': 'இயற்பியல்', 'Chemistry': 'வேதியியல்', 'Biology': 'உயிரியல்', 'Botany': 'தாவரவியல்', 'Zoology': 'விலங்கியல்',
  'Bio-Botany': 'தாவர உயிரியல்', 'Bio-Zoology': 'விலங்கு உயிரியல்', 'Computer Science': 'கணினி அறிவியல்',
  'History': 'வரலாறு', 'Geography': 'புவியியல்', 'Economics': 'பொருளியல்', 'Commerce': 'வணிகவியல்',
  'Accountancy': 'கணக்குப்பதிவியல்', 'Business Maths': 'வணிகக் கணிதம்', 'Political Science': 'அரசியல் அறிவியல்'
};

let current = 'en';
const listeners = new Set();

export function initLang(defaultLang) {
  const saved = storage.get('arcnave.uiLang');
  current = saved === 'ta' || saved === 'en' ? saved : (defaultLang === 'ta' ? 'ta' : 'en');
  applyDocLang();
  return current;
}
export function getLang() { return current; }
export function setLang(l) {
  if (l !== 'en' && l !== 'ta') return;
  current = l;
  storage.set('arcnave.uiLang', l);
  applyDocLang();
  listeners.forEach((fn) => { try { fn(l); } catch (e) { console.error(e); } });
}
export function onLang(fn) { listeners.add(fn); return () => listeners.delete(fn); }
function applyDocLang() { document.documentElement.lang = current; }

/** t('statusQueue', {n: 3}) ; t('errors.BUSY') ; arrays are returned as-is. */
export function t(key, params) {
  let v = STRINGS[current];
  for (const part of key.split('.')) v = v == null ? undefined : v[part];
  if (v === undefined) { v = STRINGS.en; for (const part of key.split('.')) v = v == null ? undefined : v[part]; }
  if (typeof v !== 'string') return v === undefined ? key : v;
  return params ? v.replace(/\{(\w+)\}/g, (m, k) => (k in params ? String(params[k]) : m)) : v;
}

export function subjectName(subject) { return current === 'ta' ? (SUBJECT_TA[subject] || subject) : subject; }
export function mediumName(m) { return m === 'ta' ? STRINGS[current].mediumTa : STRINGS[current].mediumEn; }

/** The "general answer, please verify" label in the answer's language (lang 'en' | 'ta', kind 'optional' | 'required'). */
export function verifyLabelText(lang, kind) { return (VERIFY_LABELS[lang] || VERIFY_LABELS.en)[kind] || ''; }

/** Friendly message for an error event; falls back to the generic one, never shows the raw server text. */
export function errorMessage(code) {
  const e = STRINGS[current].errors;
  return e[code] || e.INTERNAL;
}

/** Tamil UI: "வகுப்பு 10 · அறிவியல் · பக். 12-13" from the structured fields (cls, subject, page_start/end) or, as fallback, by
 *  parsing the English label "Class 10 Science, p.12-13". Unknown shapes are returned unchanged. */
export function citationLabel(c) {
  const label = (c && c.label) || '';
  if (current !== 'ta') return label;
  if (c && c.cls != null && c.subject && c.page_start != null) {       // structured fields (cls/subject/page_*) from the backend
    const p = c.page_end != null && c.page_end !== c.page_start ? `${c.page_start}-${c.page_end}` : `${c.page_start}`;
    return `வகுப்பு ${c.cls} · ${SUBJECT_TA[c.subject] || c.subject} · பக். ${p}`;
  }
  const m = /^Class\s+(\d+)\s+(.+?),\s*p\.\s*(\S+)$/.exec(label);
  return m ? `வகுப்பு ${m[1]} · ${SUBJECT_TA[m[2]] || m[2]} · பக். ${m[3]}` : label;
}
