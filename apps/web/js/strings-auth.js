// Strings for the brand/auth update (login, PIN change, consent, session-expired, menu, attachments, safety). Merged into STRINGS by i18n.js.
// Rules: the assistant is "ArcNave, the school's super-intelligence library", never a tutor/teacher. Tamil texts are first drafts
// and need a native-speaker review before students see them (listed in qa/brand-report.md).
// Label for answers that are NOT from the textbook (answer_basis "general"). Exact strings from backend/docs/GENERAL_MODE_UI_REQUESTS.md
// (the Tamil is a developer draft: needs a Tamil-speaking teacher's review). The language follows the ANSWER (Tamil script -> ta), not the UI language.
export const VERIFY_LABELS = {
  en: {
    optional: 'General answer, not from your textbook. Please verify with your textbook or teacher.',
    required: 'General answer, NOT from your textbook. Dates, definitions and names may be wrong. Check your textbook or ask your teacher before using it in an exam.'
  },
  ta: {
    optional: 'இது பொது பதில், உங்கள் பாடநூலிலிருந்து எடுக்கப்பட்டது அல்ல. உங்கள் பாடநூல் அல்லது ஆசிரியரிடம் சரிபார்த்துக் கொள்ளுங்கள்.',
    required: 'இது பொது பதில்; உங்கள் பாடநூலிலிருந்து எடுக்கப்பட்டது அல்ல. தேதிகள், வரையறைகள், பெயர்கள் தவறாக இருக்கலாம். தேர்வில் பயன்படுத்தும் முன் பாடநூலில் சரிபார்க்கவும் அல்லது ஆசிரியரிடம் கேளுங்கள்.'
  }
};

export const AUTH_STRINGS = {
  en: {
    tagline: "The school's super-intelligence library",
    // ---- shell / menu
    menu: 'Menu', account: 'Account', signedInAs: 'Signed in as {name}', language: 'Language', theme: 'Appearance',
    themeAuto: 'Match my device', themeLight: 'Light', themeDark: 'Dark', reduceMotion: 'Reduce motion',
    signOut: 'Sign out', signingOut: 'Signing out…', changeProfile: 'Class and subject', closeMenu: 'Close menu', skipToChat: 'Skip to the chat',
    aiHint: 'ArcNave is an AI and can make mistakes. Check the textbook page it shows.',
    statusThink: 'Thinking…', subjectAuto: 'All subjects (auto)',
    helpTitle: 'Need to talk to someone?', helpText: 'If you feel unsafe or very sad, talk to a trusted adult. Tele-MANAS (free, 24 hours):',
    // ---- login
    loginTitle: 'Sign in to ArcNave', loginHelp: 'Use the roll number and PIN your school gave you.',
    schoolCode: 'School code', schoolCodeHelp: 'Your teacher can tell you this.', loginId: 'Roll number', pin: 'PIN',
    showPin: 'Show PIN', hidePin: 'Hide PIN', signIn: 'Sign in', signingIn: 'Signing in…',
    forgotPin: 'Forgot your PIN? Ask your teacher to give you a new one.', staffLink: 'Teacher or school admin? Open the teacher page',
    needAll: 'Please fill in all the boxes.', lockedFor: 'Too many tries. Please wait {s} seconds and try again, or ask your teacher.',
    // ---- PIN change (forced on first login)
    pcTitle: 'Choose your own PIN', pcHelp: 'Your first PIN was made by the school. Choose a new PIN that only you know. Use 6 or more digits.',
    oldPin: 'Current PIN', newPin: 'New PIN', newPin2: 'New PIN again', savePin: 'Save new PIN', savingPin: 'Saving…',
    pinMismatch: 'The two new PINs are not the same.',
    pinProblem: {
      pin_not_digits: 'Use digits only (0 to 9).', too_short: 'Use at least 6 digits.', too_easy: 'That PIN is too easy to guess (like 123456 or 111111). Choose another.',
      matches_login: 'Do not use your roll number inside your PIN.', same_as_old: 'The new PIN must be different from the old one.'
    },
    // ---- consent
    consentTitle: 'Before you start', consentHelp: 'Please read these short notices. They tell you how ArcNave works and how your information is kept.',
    noticePrivacy: 'How ArcNave looks after your information', noticeAI: 'ArcNave is an AI',
    noticeLoading: 'Loading…', noticeFailed: 'The notice could not be loaded. Check the connection and try again.',
    accept: 'I have read this and I understand', acceptContinue: 'Continue', accepting: 'Saving…', accepted: 'Accepted',
    noticeDraft: 'This notice is a draft that the school is still checking.',
    guardianTitle: 'Waiting for your parent or guardian’s consent',
    guardianHelp: 'Because you are under 18, ArcNave needs a consent form from your parent or guardian. Your class teacher records it here. Ask your teacher, then press “Check again”.',
    checkAgain: 'Check again', stillWaiting: 'Your teacher has not recorded it yet.', consentOk: 'All set.',
    // ---- session ended (board S7)
    expiredTitle: 'You were signed out', expiredHelp: 'ArcNave signs you out after a while with no activity, to keep your account safe. Sign in again to continue.',
    expiredKeep: 'What you were typing is still in the box.', signedOutTitle: 'You are signed out', signedOutHelp: 'See you next time. If this is a shared computer, close the page too.',
    signInAgain: 'Sign in again',
    // ---- chat
    emptyTitle: 'Ask ArcNave about your textbook', emptyHelp: 'Type a question, or try one of these:',
    coverageAttachment: 'This answer is based on the file you added, not on your textbook. Check it with your teacher.',
    sourcesFile: 'From your file', attachmentSource: 'Your file',
    careTitle: 'A message from ArcNave', careHelp: 'ArcNave is a computer program. A real person can help you with this.',
    refuseTitle: 'ArcNave cannot help with this', throttleTitle: 'Let’s take a short break',
    safetyKept: 'This message is shown in full so that you can read it again.',
    statusBusy: 'ArcNave is busy. You are in line.', statusReading: 'Reading your file…',
    newChatDone: 'New chat started.',
    // ---- uploads
    attachNotEnabled: 'Adding photos and files is not switched on for your school yet.',
    attachLimits: 'Photo up to {img} MB (JPG, PNG, WEBP). Document up to {doc} MB (PDF, DOCX, TXT).',
    attachHeading: 'Your files', attachWorking: 'Reading your file. This can take a minute.',
    // ---- more error codes (auth / uploads)
    errorsExtra: {
      INVALID_CREDENTIALS: 'The roll number, school code or PIN is not correct. Check them and try again.',
      LOCKED: 'Too many tries. Please wait a little and try again, or ask your teacher.',
      SESSION_EXPIRED: 'You were signed out. Please sign in again.',
      CSRF_FAILED: 'This page needs to be reloaded. Please refresh it and try again.',
      ORIGIN_NOT_ALLOWED: 'This page could not be verified. Please open ArcNave from the school link again.',
      CONSENT_REQUIRED: 'Please read and accept the notices first.',
      PASSWORD_CHANGE_REQUIRED: 'Please choose a new PIN first.',
      WEAK_SECRET: 'That PIN is too easy to guess. Choose another.',
      LEGAL_HOLD: 'This cannot be changed right now. Please ask your teacher.',
      UPLOAD_TOO_LARGE: 'This file is too large.', UPLOAD_QUOTA: 'You have added too many files. Remove one first.',
      ATTACHMENT_NOT_READY: 'Your file is not ready yet. Please wait until it says Ready.'
    }
  },

  ta: {
    tagline: 'உங்கள் பள்ளியின் பேரறிவு நூலகம்',
    menu: 'பட்டி', account: 'கணக்கு', signedInAs: '{name} ஆக உள்நுழைந்துள்ளீர்கள்', language: 'மொழி', theme: 'தோற்றம்',
    themeAuto: 'என் சாதனத்தைப் பின்பற்று', themeLight: 'வெளிச்சம்', themeDark: 'இருள்', reduceMotion: 'அசைவைக் குறை',
    signOut: 'வெளியேறு', signingOut: 'வெளியேறுகிறது…', changeProfile: 'வகுப்பும் பாடமும்', closeMenu: 'பட்டியை மூடு', skipToChat: 'உரையாடலுக்குச் செல்',
    aiHint: 'ArcNave ஒரு செயற்கை நுண்ணறிவு; தவறு செய்யலாம். அது காட்டும் பாடநூல் பக்கத்தைச் சரிபாருங்கள்.',
    statusThink: 'யோசிக்கிறேன்…', subjectAuto: 'அனைத்துப் பாடங்களும் (தானியங்கி)',
    helpTitle: 'யாரிடமாவது பேச வேண்டுமா?', helpText: 'பாதுகாப்பற்றதாகவோ மிகவும் வருத்தமாகவோ உணர்ந்தால் நம்பிக்கையான பெரியவரிடம் பேசுங்கள். தெலி-மனஸ் (Tele-MANAS, இலவசம், 24 மணி நேரம்):',
    loginTitle: 'ArcNave-இல் உள்நுழையுங்கள்', loginHelp: 'பள்ளி உங்களுக்குக் கொடுத்த பதிவு எண்ணையும் PIN-ஐயும் பயன்படுத்துங்கள்.',
    schoolCode: 'பள்ளிக் குறியீடு', schoolCodeHelp: 'இதை உங்கள் ஆசிரியர் சொல்வார்.', loginId: 'பதிவு எண்', pin: 'PIN',
    showPin: 'PIN-ஐக் காட்டு', hidePin: 'PIN-ஐ மறை', signIn: 'உள்நுழை', signingIn: 'உள்நுழைகிறது…',
    forgotPin: 'PIN மறந்துவிட்டதா? புதிய PIN தருமாறு ஆசிரியரிடம் கேளுங்கள்.', staffLink: 'ஆசிரியரா அல்லது பள்ளி நிர்வாகியா? ஆசிரியர் பக்கத்தைத் திறக்கவும்',
    needAll: 'எல்லாக் கட்டங்களையும் நிரப்பவும்.', lockedFor: 'பல முறை முயன்றுவிட்டீர்கள். {s} வினாடி காத்திருந்து மீண்டும் முயலுங்கள், அல்லது ஆசிரியரிடம் கேளுங்கள்.',
    pcTitle: 'உங்களுக்கான PIN-ஐத் தேர்ந்தெடுங்கள்', pcHelp: 'முதல் PIN-ஐ பள்ளி உருவாக்கியது. உங்களுக்கு மட்டும் தெரிந்த புதிய PIN-ஐத் தேர்ந்தெடுங்கள். 6 அல்லது அதற்கு மேல் இலக்கங்கள் வேண்டும்.',
    oldPin: 'தற்போதைய PIN', newPin: 'புதிய PIN', newPin2: 'புதிய PIN மீண்டும்', savePin: 'புதிய PIN-ஐச் சேமி', savingPin: 'சேமிக்கிறது…',
    pinMismatch: 'இரண்டு புதிய PIN-களும் ஒன்றாக இல்லை.',
    pinProblem: {
      pin_not_digits: 'இலக்கங்களை மட்டும் பயன்படுத்துங்கள் (0 முதல் 9).', too_short: 'குறைந்தது 6 இலக்கங்கள் வேண்டும்.',
      too_easy: 'இந்த PIN ஊகிக்க மிக எளிது (123456, 111111 போல). வேறு ஒன்றைத் தேர்ந்தெடுங்கள்.',
      matches_login: 'உங்கள் பதிவு எண்ணை PIN-இல் பயன்படுத்த வேண்டாம்.', same_as_old: 'புதிய PIN பழையதிலிருந்து வேறுபட வேண்டும்.'
    },
    consentTitle: 'தொடங்குவதற்கு முன்', consentHelp: 'இந்தச் சிறு அறிவிப்புகளைப் படியுங்கள். ArcNave எப்படி இயங்குகிறது, உங்கள் தகவல் எப்படிப் பாதுகாக்கப்படுகிறது என்பதை இவை சொல்கின்றன.',
    noticePrivacy: 'உங்கள் தகவலை ArcNave எப்படிப் பாதுகாக்கிறது', noticeAI: 'ArcNave ஒரு செயற்கை நுண்ணறிவு',
    noticeLoading: 'ஏற்றப்படுகிறது…', noticeFailed: 'அறிவிப்பை ஏற்ற முடியவில்லை. இணைப்பைச் சரிபார்த்து மீண்டும் முயலுங்கள்.',
    accept: 'இதைப் படித்தேன், புரிந்துகொண்டேன்', acceptContinue: 'தொடர்', accepting: 'சேமிக்கிறது…', accepted: 'ஏற்கப்பட்டது',
    noticeDraft: 'இது பள்ளி இன்னும் சரிபார்த்துக்கொண்டிருக்கும் வரைவு அறிவிப்பு.',
    guardianTitle: 'பெற்றோர் / பாதுகாவலரின் ஒப்புதலுக்காகக் காத்திருக்கிறது',
    guardianHelp: 'நீங்கள் 18 வயதுக்குக் கீழ் என்பதால் உங்கள் பெற்றோர் அல்லது பாதுகாவலரின் ஒப்புதல் படிவம் ArcNave-க்குத் தேவை. உங்கள் வகுப்பாசிரியர் அதை இங்கே பதிவு செய்வார். ஆசிரியரிடம் கேட்டு, பிறகு “மீண்டும் பார்” அழுத்துங்கள்.',
    checkAgain: 'மீண்டும் பார்', stillWaiting: 'ஆசிரியர் இன்னும் பதிவு செய்யவில்லை.', consentOk: 'எல்லாம் தயார்.',
    expiredTitle: 'நீங்கள் வெளியேற்றப்பட்டீர்கள்', expiredHelp: 'உங்கள் கணக்கின் பாதுகாப்புக்காக, சிறிது நேரம் பயன்படுத்தாவிட்டால் ArcNave உங்களை வெளியேற்றும். தொடர மீண்டும் உள்நுழையுங்கள்.',
    expiredKeep: 'நீங்கள் எழுதிக்கொண்டிருந்தது இன்னும் கட்டத்தில் உள்ளது.', signedOutTitle: 'நீங்கள் வெளியேறிவிட்டீர்கள்', signedOutHelp: 'மீண்டும் சந்திப்போம். பொதுக் கணினியாக இருந்தால் பக்கத்தையும் மூடுங்கள்.',
    signInAgain: 'மீண்டும் உள்நுழை',
    emptyTitle: 'உங்கள் பாடநூல் பற்றி ArcNave-இடம் கேளுங்கள்', emptyHelp: 'கேள்வியை எழுதுங்கள், அல்லது இவற்றில் ஒன்றை முயலுங்கள்:',
    coverageAttachment: 'இந்தப் பதில் நீங்கள் சேர்த்த கோப்பை அடிப்படையாகக் கொண்டது; பாடநூலை அல்ல. ஆசிரியரிடம் சரிபார்த்துக் கொள்ளுங்கள்.',
    sourcesFile: 'உங்கள் கோப்பிலிருந்து', attachmentSource: 'உங்கள் கோப்பு',
    careTitle: 'ArcNave-இடமிருந்து ஒரு செய்தி', careHelp: 'ArcNave ஒரு கணினி நிரல். இதற்கு ஒரு மனிதர் உங்களுக்கு உதவ முடியும்.',
    refuseTitle: 'இதற்கு ArcNave-ஆல் உதவ முடியாது', throttleTitle: 'சிறிது இடைவெளி எடுத்துக்கொள்வோம்',
    safetyKept: 'நீங்கள் மீண்டும் படிக்கலாம் என்பதற்காக இந்தச் செய்தி முழுமையாகக் காட்டப்படுகிறது.',
    statusBusy: 'ArcNave பரபரப்பாக உள்ளது. நீங்கள் வரிசையில் உள்ளீர்கள்.', statusReading: 'உங்கள் கோப்பைப் படிக்கிறேன்…',
    newChatDone: 'புதிய உரையாடல் தொடங்கியது.',
    attachNotEnabled: 'படம் / கோப்பு சேர்க்கும் வசதி உங்கள் பள்ளிக்கு இன்னும் இயக்கப்படவில்லை.',
    attachLimits: 'படம் {img} MB வரை (JPG, PNG, WEBP). ஆவணம் {doc} MB வரை (PDF, DOCX, TXT).',
    attachHeading: 'உங்கள் கோப்புகள்', attachWorking: 'உங்கள் கோப்பைப் படிக்கிறேன். ஒரு நிமிடம் ஆகலாம்.',
    errorsExtra: {
      INVALID_CREDENTIALS: 'பதிவு எண், பள்ளிக் குறியீடு அல்லது PIN சரியில்லை. சரிபார்த்து மீண்டும் முயலுங்கள்.',
      LOCKED: 'பல முறை முயன்றுவிட்டீர்கள். சிறிது நேரம் காத்திருந்து மீண்டும் முயலுங்கள், அல்லது ஆசிரியரிடம் கேளுங்கள்.',
      SESSION_EXPIRED: 'நீங்கள் வெளியேற்றப்பட்டீர்கள். மீண்டும் உள்நுழையுங்கள்.',
      CSRF_FAILED: 'இந்தப் பக்கத்தை மீண்டும் ஏற்ற வேண்டும். புதுப்பித்து மீண்டும் முயலுங்கள்.',
      ORIGIN_NOT_ALLOWED: 'இந்தப் பக்கத்தைச் சரிபார்க்க முடியவில்லை. பள்ளி இணைப்பிலிருந்து ArcNave-ஐ மீண்டும் திறக்கவும்.',
      CONSENT_REQUIRED: 'முதலில் அறிவிப்புகளைப் படித்து ஏற்கவும்.',
      PASSWORD_CHANGE_REQUIRED: 'முதலில் புதிய PIN-ஐத் தேர்ந்தெடுங்கள்.',
      WEAK_SECRET: 'இந்த PIN ஊகிக்க மிக எளிது. வேறு ஒன்றைத் தேர்ந்தெடுங்கள்.',
      LEGAL_HOLD: 'இதை இப்போது மாற்ற முடியாது. ஆசிரியரிடம் கேளுங்கள்.',
      UPLOAD_TOO_LARGE: 'இந்தக் கோப்பு மிகப் பெரியது.', UPLOAD_QUOTA: 'நீங்கள் அதிகக் கோப்புகளைச் சேர்த்துவிட்டீர்கள். முதலில் ஒன்றை நீக்கவும்.',
      ATTACHMENT_NOT_READY: 'உங்கள் கோப்பு இன்னும் தயாராகவில்லை. “தயார்” என்று வரும் வரை காத்திருங்கள்.'
    }
  }
};
