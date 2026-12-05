//! Items 40, 53, 54: time and language awareness. Each turn gets a compact context block with the message time in
//! the user's timezone (IANA name or UTC offset, with US/EU daylight saving), location, the detected language and
//! script of the user's text (reply-language instruction), profile and the canonical session URL.

use super::util::{civil_from_days, days_from_civil};

#[derive(Debug, Clone, Default)]
pub struct TurnInfo {
    pub now_s: i64,
    /// IANA name ("Asia/Kolkata") or "UTC+05:30"; empty = utc_offset_min
    pub tz: String,
    pub utc_offset_min: i64,
    pub location: String,
    pub user_name: String,
    /// free-form profile facts (role, org, demographics the user shared)
    pub profile: Vec<(String, String)>,
    pub session_url: String,
    pub user_text: String,
    pub knowledge_cutoff: String,
}

#[derive(Clone, Copy)]
enum Dst {
    None,
    Us,
    Eu,
}

/// (standard offset minutes, DST rule, abbreviation, DST abbreviation)
fn zone(name: &str) -> Option<(i64, Dst, &'static str, &'static str)> {
    let z = match name {
        "Asia/Kolkata" | "Asia/Calcutta" | "IST" => (330, Dst::None, "IST", "IST"),
        "UTC" | "Etc/UTC" | "GMT" | "Z" => (0, Dst::None, "UTC", "UTC"),
        "Europe/London" | "Europe/Dublin" | "Europe/Lisbon" => (0, Dst::Eu, "GMT", "BST"),
        "Europe/Paris" | "Europe/Berlin" | "Europe/Madrid" | "Europe/Rome" | "Europe/Amsterdam" | "Europe/Stockholm"
        | "Europe/Warsaw" | "Europe/Zurich" | "Europe/Vienna" | "Europe/Brussels" => (60, Dst::Eu, "CET", "CEST"),
        "Europe/Athens" | "Europe/Helsinki" | "Europe/Kiev" | "Europe/Kyiv" => (120, Dst::Eu, "EET", "EEST"),
        "Europe/Moscow" => (180, Dst::None, "MSK", "MSK"),
        "America/New_York" | "America/Toronto" | "US/Eastern" => (-300, Dst::Us, "EST", "EDT"),
        "America/Chicago" | "US/Central" => (-360, Dst::Us, "CST", "CDT"),
        "America/Denver" | "US/Mountain" => (-420, Dst::Us, "MST", "MDT"),
        "America/Phoenix" => (-420, Dst::None, "MST", "MST"),
        "America/Los_Angeles" | "US/Pacific" => (-480, Dst::Us, "PST", "PDT"),
        "America/Sao_Paulo" => (-180, Dst::None, "BRT", "BRT"),
        "Asia/Dubai" => (240, Dst::None, "GST", "GST"),
        "Asia/Karachi" => (300, Dst::None, "PKT", "PKT"),
        "Asia/Dhaka" => (360, Dst::None, "BST", "BST"),
        "Asia/Kathmandu" => (345, Dst::None, "NPT", "NPT"),
        "Asia/Colombo" => (330, Dst::None, "IST", "IST"),
        "Asia/Bangkok" | "Asia/Jakarta" => (420, Dst::None, "ICT", "ICT"),
        "Asia/Singapore" | "Asia/Shanghai" | "Asia/Hong_Kong" | "Asia/Taipei" | "Australia/Perth" => (480, Dst::None, "SGT", "SGT"),
        "Asia/Tokyo" => (540, Dst::None, "JST", "JST"),
        "Asia/Seoul" => (540, Dst::None, "KST", "KST"),
        "Australia/Brisbane" => (600, Dst::None, "AEST", "AEST"),
        _ => return None,
    };
    Some(z)
}

/// "UTC+05:30" / "GMT-4" / "+0530" -> minutes
pub fn parse_offset(s: &str) -> Option<i64> {
    let t = s.trim().trim_start_matches("UTC").trim_start_matches("GMT");
    if t.is_empty() {
        return Some(0);
    }
    let (sign, rest) = match t.chars().next()? {
        '+' => (1, &t[1..]),
        '-' => (-1, &t[1..]),
        _ => return None,
    };
    let (h, m) = if let Some((h, m)) = rest.split_once(':') {
        (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?)
    } else if rest.len() == 4 {
        (rest[..2].parse().ok()?, rest[2..].parse().ok()?)
    } else {
        (rest.parse().ok()?, 0)
    };
    (h <= 14 && m < 60).then_some(sign * (h * 60 + m))
}

/// Day (since epoch) of the n-th Sunday of a month (n = -1 = last).
fn nth_sunday(y: i64, m: u32, n: i32) -> i64 {
    if n > 0 {
        let first = days_from_civil(y, m, 1);
        let wd = (first + 4).rem_euclid(7); // 0 = Sunday
        first + (7 - wd) % 7 + 7 * (n as i64 - 1)
    } else {
        let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        let last = days_from_civil(ny, nm, 1) - 1;
        last - (last + 4).rem_euclid(7)
    }
}

fn in_dst(rule: Dst, t: i64, std_off: i64) -> bool {
    let (y, _, _) = civil_from_days((t + std_off * 60).div_euclid(86_400));
    match rule {
        Dst::None => false,
        // US: 2:00 local standard time on the 2nd Sunday of March to 2:00 local daylight time on the 1st Sunday of Nov
        Dst::Us => {
            let start = nth_sunday(y, 3, 2) * 86_400 + 7200 - std_off * 60;
            let end = nth_sunday(y, 11, 1) * 86_400 + 3600 - std_off * 60;
            t >= start && t < end
        }
        // EU: 01:00 UTC on the last Sunday of March to 01:00 UTC on the last Sunday of October
        Dst::Eu => {
            let start = nth_sunday(y, 3, -1) * 86_400 + 3600;
            let end = nth_sunday(y, 10, -1) * 86_400 + 3600;
            t >= start && t < end
        }
    }
}

/// (offset minutes, abbreviation) for a zone at time t.
pub fn offset_at(tz: &str, fallback_min: i64, t: i64) -> (i64, String) {
    if let Some((off, rule, a, ad)) = zone(tz.trim()) {
        return if in_dst(rule, t, off) { (off + 60, ad.into()) } else { (off, a.into()) };
    }
    if let Some(o) = parse_offset(tz).filter(|_| !tz.trim().is_empty()) {
        return (o, fmt_off(o));
    }
    (fallback_min, fmt_off(fallback_min))
}

pub fn fmt_off(o: i64) -> String {
    format!("UTC{}{:02}:{:02}", if o < 0 { '-' } else { '+' }, o.abs() / 60, o.abs() % 60)
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
                            "November", "December"];

/// "Saturday, December 05, 2026, 3:30 PM IST (UTC+05:30)"
pub fn local_time(t: i64, tz: &str, fallback_min: i64) -> String {
    let (off, abbr) = offset_at(tz, fallback_min, t);
    let lt = t + off * 60;
    let days = lt.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let sec = lt.rem_euclid(86_400);
    let (h, mi) = (sec / 3600, (sec / 60) % 60);
    let (h12, ampm) = match h { 0 => (12, "AM"), 1..=11 => (h, "AM"), 12 => (12, "PM"), _ => (h - 12, "PM") };
    let wd = DAYS[(days + 4).rem_euclid(7) as usize];
    let full = fmt_off(off);
    let zone = if abbr == full { full } else { format!("{abbr} ({full})") };
    format!("{wd}, {} {d:02}, {y}, {h12}:{mi:02} {ampm} {zone}", MONTHS[(m - 1) as usize])
}

/// Item 40: the language and script of a message, for the reply-language rule. Native scripts by Unicode block;
/// romanized Indian languages (Tanglish, Hinglish) and major Latin-script languages by marker words.
pub fn detect_language(text: &str) -> (&'static str, &'static str) {
    let mut counts: std::collections::HashMap<&'static str, usize> = Default::default();
    let mut latin = 0usize;
    for c in text.chars() {
        let u = c as u32;
        let s = match u {
            0x0900..=0x097F => "Hindi",
            0x0B80..=0x0BFF => "Tamil",
            0x0C00..=0x0C7F => "Telugu",
            0x0C80..=0x0CFF => "Kannada",
            0x0D00..=0x0D7F => "Malayalam",
            0x0980..=0x09FF => "Bengali",
            0x0A80..=0x0AFF => "Gujarati",
            0x0A00..=0x0A7F => "Punjabi",
            0x0600..=0x06FF => "Arabic",
            0x0590..=0x05FF => "Hebrew",
            0x0400..=0x04FF => "Russian",
            0x0370..=0x03FF => "Greek",
            0x0E00..=0x0E7F => "Thai",
            0x3040..=0x30FF => "Japanese",
            0xAC00..=0xD7AF | 0x1100..=0x11FF => "Korean",
            0x4E00..=0x9FFF => "Chinese",
            _ => {
                if c.is_ascii_alphabetic() || (0x00C0..=0x024F).contains(&u) {
                    latin += 1;
                }
                continue;
            }
        };
        *counts.entry(s).or_default() += 1;
    }
    // kana anywhere means Japanese even with kanji
    if counts.contains_key("Japanese") {
        return ("Japanese", "native");
    }
    if let Some((l, n)) = counts.iter().max_by_key(|x| *x.1) {
        if *n * 2 >= latin.min(*n * 4) || *n >= 3 {
            return (l, "native");
        }
    }
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let hit = |list: &[&str]| words.iter().filter(|w| list.contains(w)).count();
    let tanglish = hit(&["enna", "illa", "panu", "pannu", "panna", "irukku", "iruku", "seri", "da", "machan", "romba", "venum",
                         "vendam", "epdi", "eppadi", "sollu", "pannunga", "aachu", "nalla", "kudu", "podu", "theriyum", "enaku", "ungaluku", "elathaum", "ku", "vei", "inniki", "innaiku", "naalaiku", "nalaiku", "kizhamai", "kilamai", "machi", "sollunga", "enakku",
                         "ungalukku", "naan", "neenga", "paaru", "paru", "vaanga", "konjam", "ippo", "appuram", "sari", "illai", "mattum", "ellam",
                         "sanikizhamai", "sanikilamai", "sanichayam", "nyayiru", "thingal", "sevvai", "velli", "aagum", "venam", "ezhuthi", "irukken", "pochu"]);
    // Tamil morphology on romanized words: -ukku / -kitta / -nga / -aachu endings
    let tanglish = tanglish + words.iter().filter(|w| w.len() > 4 && (w.ends_with("ukku") || w.ends_with("kitta") || w.ends_with("unga") || w.ends_with("aachu"))).count();
    let hinglish = hit(&["hai", "kya", "nahi", "nahin", "karo", "kaise", "kyun", "bhai", "acha", "accha", "theek", "mujhe", "kar", "hain", "aap", "batao", "chahiye"]);
    let es = hit(&["el", "la", "los", "las", "que", "por", "para", "como", "está", "qué", "gracias", "hola", "necesito"]);
    let fr = hit(&["le", "les", "des", "est", "pour", "avec", "je", "vous", "merci", "bonjour", "une", "pas"]);
    let de = hit(&["der", "die", "das", "und", "ist", "nicht", "ich", "bitte", "danke", "mit", "für", "ein"]);
    let pt = hit(&["você", "não", "obrigado", "olá", "uma", "com", "para", "isso", "preciso"]);
    let id = hit(&["saya", "tidak", "apa", "bisa", "dengan", "untuk", "terima", "kasih", "yang"]);
    let best = [("Tanglish (romanized Tamil)", tanglish), ("Hinglish (romanized Hindi)", hinglish), ("Spanish", es), ("French", fr),
                ("German", de), ("Portuguese", pt), ("Indonesian", id)]
        .into_iter().max_by_key(|x| x.1).unwrap();
    if best.1 >= 2 || (best.1 == 1 && words.len() <= 3) {
        return (best.0, "latin");
    }
    ("English", "latin")
}

/// The per-turn block, kept to a few short lines.
pub fn render(t: &TurnInfo) -> String {
    let mut out = vec![format!("Now (user's local time; use it for today, tomorrow, weekdays and deadlines): {}", local_time(t.now_s, &t.tz, t.utc_offset_min))];
    if !t.location.is_empty() {
        out.push(format!("User location: {}", t.location));
    }
    if !t.user_text.trim().is_empty() {
        let (lang, script) = detect_language(&t.user_text);
        if lang != "English" {
            out.push(format!("User writes in {lang}{}: reply in the same language and script.",
                             if script == "latin" && lang.contains("romanized") { ", Latin letters" } else { "" }));
        }
    }
    if !t.user_name.is_empty() {
        out.push(format!("User: {}", t.user_name));
    }
    for (k, v) in &t.profile {
        out.push(format!("{k}: {v}"));
    }
    if !t.session_url.is_empty() {
        out.push(format!("Session URL: {}", t.session_url));
    }
    if !t.knowledge_cutoff.is_empty() {
        out.push(format!("Model knowledge may end around {}: verify later events with search.", t.knowledge_cutoff));
    }
    format!("<turn_context>\n{}\n</turn_context>", out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: i64 = 1_796_464_802; // 2026-12-05T10:00:02Z

    #[test]
    fn ist_and_offsets() {
        assert_eq!(local_time(T, "Asia/Calcutta", 0), "Saturday, December 05, 2026, 3:30 PM IST (UTC+05:30)");
        assert_eq!(local_time(T, "UTC-04:00", 0), "Saturday, December 05, 2026, 6:00 AM UTC-04:00");
        assert_eq!(local_time(T, "", 330), "Saturday, December 05, 2026, 3:30 PM UTC+05:30");
        assert_eq!(parse_offset("+0545"), Some(345));
        assert_eq!(parse_offset("GMT-3"), Some(-180));
        assert_eq!(parse_offset("bogus"), None);
    }

    #[test]
    fn daylight_saving() {
        // 2026-07-01T12:00Z: New York EDT (-4), London BST (+1); December: EST/GMT
        let jul = days_from_civil(2026, 7, 1) * 86_400 + 43_200;
        assert_eq!(offset_at("America/New_York", 0, jul), (-240, "EDT".into()));
        assert_eq!(offset_at("Europe/London", 0, jul), (60, "BST".into()));
        assert_eq!(offset_at("America/New_York", 0, T).0, -300);
        assert_eq!(offset_at("Europe/Berlin", 0, T), (60, "CET".into()));
        // 2026 US DST starts Sunday March 8
        assert_eq!(civil_from_days(nth_sunday(2026, 3, 2)), (2026, 3, 8));
        assert_eq!(civil_from_days(nth_sunday(2026, 10, -1)), (2026, 10, 25));
    }

    #[test]
    fn languages() {
        assert_eq!(detect_language("Can you summarize this report?").0, "English");
        assert_eq!(detect_language("இந்த அறிக்கையை சுருக்கவும்").0, "Tamil");
        assert_eq!(detect_language("इस रिपोर्ट का सारांश दो").0, "Hindi");
        assert_eq!(detect_language("enna aachu, report ready ah illa da").0, "Tanglish (romanized Tamil)");
        assert_eq!(detect_language("Inniki Sanichayam (Saturday).").0, "Tanglish (romanized Tamil)");
        assert_eq!(detect_language("Community meeting at the bunga lodge").0, "English");
        assert_eq!(detect_language("bhai ye kya hai, report kaise banega").0, "Hinglish (romanized Hindi)");
        assert_eq!(detect_language("¿Qué es esto? Necesito el informe para la reunión").0, "Spanish");
        assert_eq!(detect_language("これは何ですか").0, "Japanese");
        assert_eq!(detect_language("이것은 무엇입니까").0, "Korean");
    }

    #[test]
    fn render_block() {
        let t = TurnInfo { now_s: T, tz: "Asia/Kolkata".into(), location: "Chennai, IN".into(), user_name: "Sabari".into(),
                           session_url: "https://arcmate.local/s/abc".into(), user_text: "romba nalla, seri da".into(), ..Default::default() };
        let r = render(&t);
        assert!(r.contains("3:30 PM IST"));
        assert!(r.contains("Chennai"));
        assert!(r.contains("Tanglish"));
        assert!(r.contains("Session URL: https://arcmate.local/s/abc"));
    }
}
