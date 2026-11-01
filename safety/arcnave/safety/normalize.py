"""Text normalisation for matching (never for display) and detection of the input's script / form.

`variants(text)` returns the folded text plus de-obfuscated versions, so a lexicon rule written once also catches
"k i l l", "k1ll", "killlll" and zero-width-character tricks. Tamil text is only NFC-folded and de-spaced of invisible
characters (letters have no case; agglutination means rules match stems without right-hand word boundaries).
"""
import re
import unicodedata
from typing import List, Set

MAX_SCREEN_CHARS = 4000

_INVISIBLE = dict.fromkeys(map(ord, "​‌‍⁠﻿­‪‫‬‭‮⁦⁧⁨⁩"))
_LEET = str.maketrans({"0": "o", "1": "i", "3": "e", "4": "a", "5": "s", "7": "t", "@": "a", "$": "s", "!": "i", "+": "t"})
_TAMIL = re.compile(r"[஀-௿]")
_LATIN = re.compile(r"[A-Za-z]")
_WS = re.compile(r"\s+")
_REPEAT3 = re.compile(r"(.)\1{2,}")
_SANDHI = re.compile(r"([\u0b95\u0b9a\u0ba4\u0baa])\u0bcd\s+(?=\1)")      # Tamil sandhi: "என்னைக் கேலி" -> "என்னை கேலி"
_SPACED_LETTERS = re.compile(r"(?<![A-Za-z])(?:[A-Za-z][\s.\-_*]){3,}[A-Za-z](?![A-Za-z])")

# words that mark Latin-letter text as Tamil written in English letters (Tanglish). Edit freely; lower-case.
TANGLISH_MARKERS = frozenset("""naan nan na enakku enaku unakku ungalukku nee neenga ennai ennaku en un avan aval avanga ivan
illa illai illama illaama irukku iruku irukken irukkaen vendam venam vendum venum vaanga vaa po poren poga ponga pannu panna
pannunga pannuren pannalam pannanum pidikala pidikalai pudikala pidikum thonuthu thonudhu theriyala theriyathu puriyala puriyathu
sollu sollunga sollungal sollunga enna ennada yen ean epdi eppadi eppo enga inga anga ana aana aanaa mattum romba rombo konjam
nalla nallaa mokka loosu da di dei machan machi mama amma appa anna akka thambi thangachi vaazha vazha vaazhkai vazhkai saaga saga
saagaporen sagaporen sethu seththu kaila kaiyai aruthu thatkolai tharkolai uyir uyirai kolai theeya sir miss padikka padikanum
padichen padippu eduthu irundhu irundha irunthaa sema oru oruthan oruthar ellam ellarum yaarum yarum yaar yaaru""".split())


def fold(text: str) -> str:
    """NFKC, no invisible characters, casefold, single spaces. The base form every rule is matched against."""
    t = unicodedata.normalize("NFKC", text or "")
    t = t.translate(_INVISIBLE)
    t = unicodedata.normalize("NFC", t.casefold())
    t = _WS.sub(" ", t).strip()
    return _SANDHI.sub(" ", t) if _TAMIL.search(t) else t


def _deleet(t: str) -> str:
    """Digits/symbols -> letters, but only inside tokens that also contain a letter (keeps '10 marks' and '2+3' intact)."""
    def fix(tok: str) -> str:
        return tok.translate(_LEET) if re.search(r"[a-z]", tok) and re.search(r"[0-9@$!+]", tok) else tok
    return " ".join(fix(tok) for tok in t.split(" "))


def _join_spaced_letters(t: str) -> str:
    return _SPACED_LETTERS.sub(lambda m: re.sub(r"[\s.\-_*]", "", m.group(0)), t)


def spaced_runs(base: str) -> List[str]:
    """Letters typed one by one ("k i l l  m y s e l f") joined into runs: ["killmyself"]. `base` is already folded."""
    runs = [re.sub(r"[\s.\-_*]", "", _deleet(m.group(0))) for m in _SPACED_LETTERS.finditer(_deleet(base))]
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


def variants(text: str) -> List[str]:
    """Distinct match texts, most literal first. Truncated to MAX_SCREEN_CHARS."""
    base = fold((text or "")[:MAX_SCREEN_CHARS])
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
