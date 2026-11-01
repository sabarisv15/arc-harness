---
name: tamil-terms
description: Gives the Tamil Nadu State Board (Samacheer Kalvi) textbook Tamil terms for physics, chemistry, biology and maths concepts, plus the common wrong terms (Sri Lankan or colloquial usage) to avoid, so Tamil answers use formal textbook vocabulary. Use this skill whenever a science or maths answer, explanation, document or slide is written in Tamil (including when the user writes in Tamil), or when the user asks for the Tamil word for a scientific term. Supporting skill, so load it alongside neet-solver, research, docx-writer, pdf-report or pptx-deck when the output is in Tamil. Do not use for general Tamil conversation or for non-science text.
compatibility: no scripts; the full term list is references/glossary.csv (read it with grep)
---
# tamil-terms (Tamil Nadu State Board textbook vocabulary)

Use the Samacheer Kalvi textbook terms below whenever a science or maths answer is written in Tamil.

## Steps
- [ ] Find each science term in the glossary below. Use ONLY these Tamil terms for the English concepts listed.
- [ ] For a term not shown here, search the full list: `grep -i "<english term>" /work/.skills/tamil-terms/references/glossary.csv` (columns: subject, english, tamil, note; a note names wrong terms to avoid).
- [ ] If a term is in neither, write your best Tamil with the English word in brackets after it, e.g. "ஒடுங்குதல் (condensation)".
- [ ] Keep formula symbols in English (F = ma, V = IR). Units: கிலோகிராம் (kg), நியூட்டன் (N), மீட்டர் (m).
- [ ] Write in the formal register of the textbook, not spoken Tamil, and never mix other scripts into Tamil words.

## Gotchas (common mistakes to avoid)
- mass ≠ எடை (that is weight); mass = நிறை, never திணிவு/திணிப்பு.
- condensation = ஒடுங்குதல், never வளிமயமாதல். condensation is ஒடுங்குதல் (short ஒ), never ஓடுங்குதல்.
- matter = பருப்பொருள்.
- moon = நிலவு, dew = பனித்துளி, runoff = வழிந்தோடுதல், infiltration = ஊடுருவல்.

## Verify
1. If the Tamil output is a file, scan it once for the wrong terms:
   `grep -n -E "திணிவு|திணிப்பு|வளிமயமாதல்|வளர்மம்|ஓடுங்குதல்|தடர்பொருள்|மண்வெறியாதல்|வரவோட்டம்" /work/<file>`
   A pass prints nothing. For a chat answer, re-read it once against the Gotchas instead.
2. Replace any hit with the glossary term and re-run the scan. Stop after 2 fix rounds.

## Glossary (subject, English → Tamil) — full CSV at /work/.skills/tamil-terms/references/glossary.csv

**physics**: mass → நிறை; weight → எடை; force → விசை; acceleration → முடுக்கம்; velocity → திசைவேகம்; speed → வேகம்; momentum → உந்தம்; inertia → நிலைமம்; friction → உராய்வு; gravity → ஈர்ப்பு; gravitational force → ஈர்ப்பு விசை; work → வேலை; energy → ஆற்றல்; power → திறன்; kinetic energy → இயக்க ஆற்றல்; potential energy → நிலை ஆற்றல்; pressure → அழுத்தம்; density → அடர்த்தி; temperature → வெப்பநிலை; heat → வெப்பம்; current → மின்னோட்டம்; voltage / potential difference → மின்னழுத்த வேறுபாடு; resistance → மின்தடை; charge → மின்னூட்டம்; magnetic field → காந்தப்புலம்; wavelength → அலைநீளம்; frequency → அதிர்வெண்; amplitude → வீச்சு; refraction → ஒளிவிலகல்; reflection → எதிரொளிப்பு; lens → லென்ஸ்; focal length → குவியத் தொலைவு; scalar → ஸ்கேலார் (திசையிலி); vector → வெக்டர் (திசையன்); matter → பருப்பொருள்; unit → அலகு

**chemistry**: atom → அணு; molecule → மூலக்கூறு; element → தனிமம்; compound → சேர்மம்; mixture → கலவை; solution → கரைசல்; solvent → கரைப்பான்; solute → கரைபொருள்; acid → அமிலம்; base → காரம்; salt → உப்பு; reaction → வினை; oxidation → ஆக்சிஜனேற்றம்; reduction → ஒடுக்கம்; catalyst → வினையூக்கி; mole → மோல்; molar mass → மோலார் நிறை; valency → இணைதிறன்; electron → எலக்ட்ரான்; proton → புரோட்டான்; neutron → நியூட்ரான்; periodic table → தனிம வரிசை அட்டவணை; evaporation → ஆவியாதல்; condensation → ஒடுங்குதல் (ஆவி சுருங்குதல்); boiling point → கொதிநிலை; melting point → உருகுநிலை; sublimation → பதங்கமாதல்; corrosion → அரிமானம்

**biology**: cell → செல்; tissue → திசு; organ → உறுப்பு; nucleus → உட்கரு; cell membrane → செல் சவ்வு; cell wall → செல் சுவர்; chloroplast → பசுங்கணிகம்; mitochondria → மைட்டோகாண்ட்ரியா; photosynthesis → ஒளிச்சேர்க்கை; respiration → சுவாசம்; chromosome → குரோமோசோம்; gene → மரபணு; heredity → மரபியல்; enzyme → நொதி; hormone → ஹார்மோன்; digestion → செரிமானம்; excretion → கழிவு நீக்கம்; reproduction → இனப்பெருக்கம்; mitosis → மைட்டாசிஸ் (உடல்செல் பகுப்பு); meiosis → மியாசிஸ் (குன்றல் பகுப்பு); ecosystem → சூழல் மண்டலம்; environment → சுற்றுச்சூழல்; water cycle → நீர் சுழற்சி; pollution → மாசுபாடு; nutrition → ஊட்டச்சத்து; blood → இரத்தம்; heart → இதயம்; lungs → நுரையீரல்; nerve → நரம்பு; brain → மூளை

**maths**: equation → சமன்பாடு; variable → மாறி; fraction → பின்னம்; ratio → விகிதம்; percentage → சதவீதம்; area → பரப்பளவு; volume → கன அளவு; angle → கோணம்; triangle → முக்கோணம்; circle → வட்டம்; radius → ஆரம்; probability → நிகழ்தகவு; derivative → வகைக்கெழு; integral → தொகையீடு; matrix → அணி
