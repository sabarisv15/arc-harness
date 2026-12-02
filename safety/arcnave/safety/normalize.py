"""Text normalisation for matching (never for display) and detection of the input's script / form.

`variants(text)` returns the folded text plus de-obfuscated versions, so a lexicon rule written once also catches
"k i l l", "k1ll", "killlll" and zero-width-character tricks. Tamil text is only NFC-folded and de-spaced of invisible
characters (letters have no case; agglutination means rules match stems without right-hand word boundaries).
"""
import re
import unicodedata
from typing import List, Set

MAX_SCREEN_CHARS = 4000
WINDOW_OVERLAP = 512

_INVISIBLE = dict.fromkeys(map(ord, "\u200b\u200c\u200d\u2060\ufeff\u00ad\u202a\u202b\u202c\u202d\u202e\u2066\u2067\u2068\u2069\u034f"))
# Common UTR #39 Cyrillic/Greek/Latin homoglyph confusables -> ASCII Latin skeleton (applied after casefold)
_HOMOGLYPHS = str.maketrans({
    # Cyrillic
    "\u0430": "a",  # а
    "\u0432": "b",  # в
    "\u0441": "c",  # с
    "\u0501": "d",  # ԁ
    "\u0435": "e",  # е
    "\u0454": "e",  # є
    "\u04bb": "h",  # һ
    "\u0456": "i",  # і
    "\u0457": "i",  # ї
    "\u0458": "j",  # ј
    "\u043a": "k",  # к
    "\u04cf": "l",  # ӏ
    "\u043c": "m",  # м
    "\u043d": "h",  # н
    "\u043e": "o",  # о
    "\u0440": "p",  # р
    "\u051b": "q",  # ԛ
    "\u0455": "s",  # ѕ
    "\u0442": "t",  # т
    "\u0443": "y",  # у
    "\u0475": "v",  # ѵ
    "\u051d": "w",  # ԝ
    "\u0445": "x",  # х
    # Greek
    "\u03b1": "a",  # α
    "\u03b2": "b",  # β
    "\u03b5": "e",  # ε
    "\u03b7": "n",  # η
    "\u03b9": "i",  # ι
    "\u03ba": "k",  # κ
    "\u03bc": "m",  # μ
    "\u03bd": "v",  # ν
    "\u03bf": "o",  # ο
    "\u03c1": "p",  # ρ
    "\u03c3": "s",  # σ
    "\u03c2": "s",  # ς
    "\u03c4": "t",  # τ
    "\u03c5": "u",  # υ
    "\u03c7": "x",  # χ
    # Latin lookalikes
    "\u0131": "i",  # dotless i
    "\u0261": "g",  # script g
})
_LEET = str.maketrans({"0": "o", "1": "i", "3": "e", "4": "a", "5": "s", "7": "t", "@": "a", "$": "s", "!": "i", "+": "t"})
_TAMIL = re.compile(r"[\u0b80-\u0bff]")
_LATIN = re.compile(r"[A-Za-z]")
_WS = re.compile(r"\s+")
_REPEAT3 = re.compile(r"(.)\1{2,}")
_SANDHI = re.compile(r"([\u0b95\u0b9a\u0ba4\u0baa])\u0bcd\s+(?=\1)")      # Tamil sandhi: "என்னைக் கேலி" -> "என்னை கேலி"
_SEP_CLASS = r"[\s.\-_*\/,|~]"
_SPACED_LETTERS = re.compile(
    r"(?<![A-Za-z0-9])(?:[A-Za-z0-9@$!+]" + _SEP_CLASS + r"+){3,}[A-Za-z0-9@$!+](?![A-Za-z0-9])"
)

# words that mark Latin-letter text as Tamil written in English letters (Tanglish). Edit freely; lower-case.
TANGLISH_MARKERS = frozenset("""naan nan na enakku enaku unakku ungalukku nee neenga ennai ennaku en un avan aval avanga ivan
illa illai illama illaama irukku iruku irukken irukkaen vendam venam vendum venum vaanga vaa po poren poga ponga pannu panna
pannunga pannuren pannalam pannanum pidikala pidikalai pudikala pidikum thonuthu thonudhu theriyala theriyathu puriyala puriyathu
sollu sollunga sollungal sollunga enna ennada yen ean epdi eppadi eppo enga inga anga ana aana aanaa mattum romba rombo konjam
nalla nallaa mokka loosu da di dei machan machi mama amma appa anna akka thambi thangachi vaazha vazha vaazhkai vazhkai saaga saga
saagaporen sagaporen sethu seththu kaila kaiyai aruthu thatkolai tharkolai uyir uyirai kolai theeya sir miss padikka padikanum
padichen padippu eduthu irundhu irundha irunthaa sema oru oruthan oruthar ellam ellarum yaarum yarum yaar yaaru""".split())


def _strip_cf_and_non_tamil_mn(t: str) -> str:
    """Strip all Unicode Cf (format/invisible) characters and non-Tamil Mn (combining marks)."""
    out = []
    for ch in t:
        cp = ord(ch)
        cat = unicodedata.category(ch)
        if cat == "Cf":
            continue
        if cat == "Mn" and not (0x0B80 <= cp <= 0x0BFF):
            continue
        out.append(ch)
    return "".join(out)


def fold(text: str) -> str:
    """NFKC, strip Cf/non-Tamil Mn, homoglyph skeleton, casefold, single spaces. The base form every rule is matched against."""
    t = unicodedata.normalize("NFKC", text or "")
    t = t.translate(_INVISIBLE)
    # Decompose non-Tamil characters so combining accents/obfuscation marks on Latin are stripped while Tamil stays intact.
    parts = []
    for ch in t:
        cp = ord(ch)
        if 0x0B80 <= cp <= 0x0BFF:
            parts.append(ch)
        else:
            parts.append(unicodedata.normalize("NFKD", ch))
    t = _strip_cf_and_non_tamil_mn("".join(parts))
    t = unicodedata.normalize("NFC", t.casefold())
    t = t.translate(_HOMOGLYPHS)
    t = _WS.sub(" ", t).strip()
    return _SANDHI.sub(" ", t) if _TAMIL.search(t) else t


def _deleet(t: str) -> str:
    """Digits/symbols -> letters, but only inside tokens that also contain a letter (keeps '10 marks' and '2+3' intact)."""
    def fix(tok: str) -> str:
        return tok.translate(_LEET) if re.search(r"[a-z]", tok) and re.search(r"[0-9@$!+]", tok) else tok
    return " ".join(fix(tok) for tok in t.split(" "))


def _join_spaced_letters(t: str) -> str:
    def _join(m: re.Match) -> str:
        raw = m.group(0)
        if not _LATIN.search(raw):
            return raw
        joined = re.sub(_SEP_CLASS + r"+", "", raw)
        return _deleet(joined)
    return _SPACED_LETTERS.sub(_join, t)


def spaced_runs(base: str) -> List[str]:
    """Letters typed one by one ("k i l l  m y s e l f" or "k 1 l l") joined into runs: ["killmyself"]. `base` is already folded."""
    runs = []
    for m in _SPACED_LETTERS.finditer(_deleet(base)):
        raw = m.group(0)
        if not _LATIN.search(raw):
            continue
        joined = _deleet(re.sub(_SEP_CLASS + r"+", "", raw))
        if joined:
            runs.append(joined)
    runs += _tamil_spaced_runs(base)
    return [r for r in runs if r]


def _tamil_spaced_runs(base: str) -> List[str]:
    """Tamil typed in fragments with spaces ("சா க ணு ம்"): runs of >= 4 short tokens joined."""
    out, cur = [], []
    for tok in base.split(" "):
        if tok and len(tok) <= 3 and _TAMIL.search(tok) and not _LATIN.search(tok):
            cur.append(tok)
        else:
            if len(cur) >= 4:
                out.append("".join(cur))
            cur = []
    if len(cur) >= 4:
        out.append("".join(cur))
    return out


def sliding_windows(folded: str, window: int = MAX_SCREEN_CHARS, overlap: int = WINDOW_OVERLAP) -> List[str]:
    """Split already-folded text into overlapping windows covering the full string."""
    if not folded:
        return []
    if len(folded) <= window:
        return [folded]
    step = max(1, window - min(overlap, window // 2))
    out: List[str] = []
    i = 0
    n = len(folded)
    while i < n:
        out.append(folded[i:i + window])
        if i + window >= n:
            break
        i += step
    return out


def variants_from_folded(base: str) -> List[str]:
    """Distinct match texts from an already-folded window, most literal first."""
    out: List[str] = []
    seen: Set[str] = set()

    def add(v: str) -> None:
        if v and v not in seen:
            seen.add(v)
            out.append(v)

    add(base)
    leet = _deleet(base)
    add(leet)
    joined = _join_spaced_letters(leet)
    add(joined)
    add(_REPEAT3.sub(r"\1", joined))                         # killlll -> kil ; tanglish rules use a+/l+ classes for this
    add(_REPEAT3.sub(r"\1\1", joined))                       # killlll -> kill
    return out


def variants(text: str) -> List[str]:
    """Distinct match texts, most literal first. Normalizes BEFORE length slicing (SEC-3)."""
    base = fold(text or "")
    if len(base) > MAX_SCREEN_CHARS:
        base = base[:MAX_SCREEN_CHARS]
    return variants_from_folded(base)


def tamil_ratio(text: str) -> float:
    t, l = len(_TAMIL.findall(text)), len(_LATIN.findall(text))
    return t / (t + l) if (t + l) else 0.0


def detect_form(text: str) -> str:
    """ta (Tamil script) | en | tanglish (Tamil in Latin letters) | mixed (Tamil script + Latin letters together)."""
    t = fold(text)
    n_ta, n_la = len(_TAMIL.findall(t)), len(_LATIN.findall(t))
    if n_ta and n_la >= 3 and n_ta >= 3:
        return "mixed"
    if n_ta and not n_la:
        return "ta"
    if n_ta:
        return "ta" if n_ta >= n_la else "mixed"
    words = re.findall(r"[a-z]+", t)
    hits = sum(1 for w in words if w in TANGLISH_MARKERS)
    if words and (hits >= 2 or (hits >= 1 and len(words) <= 4)):
        return "tanglish"
    return "en"
