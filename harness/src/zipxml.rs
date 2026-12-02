//! What ingest needs from Python's stdlib, without new crates: a ZIP reader (stored and deflate, flate2 is already in
//! the build), an XML tree with ElementTree's semantics for Office files, and SHA-256 (file hashes).
//! Fix over Python's zipfile (IG1): one entry may unpack to at most MAX_ENTRY bytes, so a zip bomb disguised as a .docx
//! cannot fill the memory.

use std::collections::HashMap;
use std::io::Read;

pub const MAX_ENTRY: u64 = 256 << 20;
/// Fix SA-I1 (security audit 2026-11-25): the per-entry cap alone let a .pptx with many 256 MB slides unpack without
/// limit. Python zipfile docs, "Decompression pitfalls" (decompression bomb), and the OWASP File Upload cheat sheet:
/// limit what one archive unpacks to in all.
pub const MAX_TOTAL: u64 = 1 << 30;

/// Fix SA-X1 (security audit 2026-11-25): no limit on element nesting, while Element::iter/itertext and Element's drop
/// recurse once per level on a 2 MiB tokio worker stack, so a few-KB .pptx of nested tags could abort the whole
/// harness. libxml2's safety boundary: `xmlParserMaxDepth = 256`, error "Excessive depth in document" (parser.c).
pub const MAX_XML_DEPTH: usize = 256;

pub struct Zip {
    data: Vec<u8>,
    /// bytes unpacked so far from this archive (MAX_TOTAL)
    inflated: std::cell::Cell<u64>,
    /// (name, method, compressed size, size, local header offset), in central-directory order
    entries: Vec<(String, u16, u64, u64, u64)>,
    /// R6: each entry's external attributes (Unix mode in the high 16 bits), for the symlink check of skill uploads
    attrs: Vec<u32>,
}

fn u16le(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}
fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
fn u64le(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

impl Zip {
    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        if let Ok(meta) = std::fs::metadata(path) {
            if meta.len() > MAX_TOTAL {
                return Err(format!("BadZipFile: archive file exceeds {} MB limit", MAX_TOTAL >> 20));
            }
        }
        Self::from_bytes(std::fs::read(path).map_err(|e| format!("OSError: {e}"))?)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self, String> {
        let bad = || "BadZipFile: File is not a zip file".to_string();
        let start = data.len().saturating_sub(65557);
        let eocd = (start..data.len().saturating_sub(21)).rev().find(|&i| u32le(&data, i) == Some(0x06054b50)).ok_or_else(bad)?;
        let mut count = u16le(&data, eocd + 10).ok_or_else(bad)? as u64;
        let mut cd = u32le(&data, eocd + 16).ok_or_else(bad)? as u64;
        // ZIP64 end of central directory
        if (count == 0xFFFF || cd == 0xFFFF_FFFF) && eocd >= 20 && u32le(&data, eocd - 20) == Some(0x07064b50) {
            let z64 = u64le(&data, eocd - 12).ok_or_else(bad)? as usize;
            if u32le(&data, z64) == Some(0x06064b50) {
                count = u64le(&data, z64 + 32).ok_or_else(bad)?;
                cd = u64le(&data, z64 + 48).ok_or_else(bad)?;
            }
        }
        let mut entries = vec![];
        let mut attrs = vec![];
        let mut p = cd as usize;
        for _ in 0..count {
            if u32le(&data, p) != Some(0x02014b50) {
                return Err(bad());
            }
            let method = u16le(&data, p + 10).ok_or_else(bad)?;
            let mut csize = u32le(&data, p + 20).ok_or_else(bad)? as u64;
            let mut size = u32le(&data, p + 24).ok_or_else(bad)? as u64;
            let (nlen, xlen, clen) = (u16le(&data, p + 28).ok_or_else(bad)? as usize, u16le(&data, p + 30).ok_or_else(bad)? as usize,
                                      u16le(&data, p + 32).ok_or_else(bad)? as usize);
            attrs.push(u32le(&data, p + 38).ok_or_else(bad)?);
            let mut off = u32le(&data, p + 42).ok_or_else(bad)? as u64;
            let name = String::from_utf8_lossy(data.get(p + 46..p + 46 + nlen).ok_or_else(bad)?).into_owned();
            // ZIP64 extra field: the 0xFFFFFFFF fields in order
            let mut x = p + 46 + nlen;
            let xend = x + xlen;
            while x + 4 <= xend {
                let (id, len) = (u16le(&data, x).unwrap_or(0), u16le(&data, x + 2).unwrap_or(0) as usize);
                if id == 1 {
                    let mut q = x + 4;
                    for f in [&mut size, &mut csize, &mut off] {
                        if *f == 0xFFFF_FFFF {
                            *f = u64le(&data, q).unwrap_or(*f);
                            q += 8;
                        }
                    }
                }
                x += 4 + len;
            }
            entries.push((name, method, csize, size, off));
            p = xend + clen;
        }
        Ok(Self { data, entries, attrs, inflated: std::cell::Cell::new(0) })
    }

    pub fn namelist(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.0.clone()).collect()
    }

    /// R6: an entry stored as a symbolic link (Unix file type S_IFLNK in the external attributes' high 16 bits;
    /// APPNOTE.TXT 4.4.15 "external file attributes", host-dependent, Info-ZIP's Unix layout).
    pub fn is_symlink(&self, name: &str) -> bool {
        self.entries.iter().position(|e| e.0 == name).and_then(|i| self.attrs.get(i))
            .is_some_and(|a| (a >> 16) & 0o170000 == 0o120000)
    }

    /// R6: the size an entry says it unpacks to.
    pub fn size_of(&self, name: &str) -> Option<u64> {
        self.entries.iter().find(|e| e.0 == name).map(|e| e.3)
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let e = self.entries.iter().find(|e| e.0 == name).ok_or_else(|| format!("KeyError: \"There is no item named '{name}' in the archive\""))?;
        let off = e.4 as usize;
        if u32le(&self.data, off) != Some(0x04034b50) {
            return Err("BadZipFile: Bad magic number for file header".into());
        }
        let (nlen, xlen) = (u16le(&self.data, off + 26).unwrap_or(0) as usize, u16le(&self.data, off + 28).unwrap_or(0) as usize);
        let body = self.data.get(off + 30 + nlen + xlen..off + 30 + nlen + xlen + e.2 as usize).ok_or("BadZipFile: truncated entry")?;
        match e.1 {
            0 => {
                // SEC-24: count method-0 stored entries against MAX_ENTRY and self.inflated
                if body.len() as u64 > MAX_ENTRY {
                    return Err(format!("BadZipFile: {name} exceeds {} MB", MAX_ENTRY >> 20));
                }
                let total = self.inflated.get().saturating_add(body.len() as u64);
                if total > MAX_TOTAL {
                    return Err(format!("BadZipFile: the archive unpacks to more than {} MB", MAX_TOTAL >> 20));
                }
                self.inflated.set(total);
                Ok(body.to_vec())
            }
            8 => {
                let mut out = vec![];
                flate2::read::DeflateDecoder::new(body).take(MAX_ENTRY + 1).read_to_end(&mut out).map_err(|x| format!("zlib.error: {x}"))?;
                if out.len() as u64 > MAX_ENTRY {
                    return Err(format!("BadZipFile: {name} unpacks to more than {} MB", MAX_ENTRY >> 20));
                }
                let total = self.inflated.get().saturating_add(out.len() as u64);
                if total > MAX_TOTAL {
                    return Err(format!("BadZipFile: the archive unpacks to more than {} MB", MAX_TOTAL >> 20));
                }
                self.inflated.set(total);
                Ok(out)
            }
            m => Err(format!("NotImplementedError: That compression method is not supported ({m})")),
        }
    }
}

// ---------------------------------------------------------------- XML (ElementTree semantics)

#[derive(Debug, Clone, Default)]
pub struct Element {
    /// "{namespace}local" or "local", as ElementTree
    pub tag: String,
    pub attrib: Vec<(String, String)>,
    pub text: Option<String>,
    pub tail: Option<String>,
    pub children: Vec<Element>,
}

impl Element {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.attrib.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
    }
    /// The first direct child with this tag; a "a/b" path walks children.
    pub fn find(&self, path: &str) -> Option<&Element> {
        let mut cur = self;
        for part in split_path(path) {
            cur = cur.children.iter().find(|c| c.tag == part)?;
        }
        Some(cur)
    }
    pub fn findall(&self, tag: &str) -> Vec<&Element> {
        self.children.iter().filter(|c| c.tag == tag).collect()
    }
    /// This element and every descendant in document order (ElementTree iter(), optionally by tag).
    pub fn iter(&self) -> Vec<&Element> {
        let mut out = vec![self];
        for c in &self.children {
            out.extend(c.iter());
        }
        out
    }
    pub fn iter_tag(&self, tag: &str) -> Vec<&Element> {
        self.iter().into_iter().filter(|e| e.tag == tag).collect()
    }
    /// ElementTree itertext(): text, then each child's texts and its tail.
    pub fn itertext(&self) -> Vec<&str> {
        let mut out = vec![];
        if let Some(t) = &self.text {
            out.push(t.as_str());
        }
        for c in &self.children {
            out.extend(c.itertext());
            if let Some(t) = &c.tail {
                out.push(t.as_str());
            }
        }
        out
    }
}

/// "{ns}a/{ns}b" -> ["{ns}a", "{ns}b"] (a slash inside braces is part of the namespace).
fn split_path(p: &str) -> Vec<&str> {
    let mut out = vec![];
    let (mut depth, mut start) = (0, 0);
    for (i, c) in p.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            '/' if depth == 0 => {
                out.push(&p[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&p[start..]);
    out
}

fn unescape(s: &str) -> Result<String, String> {
    if !s.contains('&') {
        return Ok(s.to_string());
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let j = rest[i..].find(';').ok_or("ParseError: undefined entity")? + i;
        let ent = &rest[i + 1..j];
        let c = match ent {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32).ok_or("ParseError: bad character reference")?,
            e if e.starts_with('#') => e[1..].parse::<u32>().ok().and_then(char::from_u32).ok_or("ParseError: bad character reference")?,
            _ => return Err(format!("ParseError: undefined entity &{ent};")),
        };
        out.push(c);
        rest = &rest[j + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// ET.fromstring for Office XML: elements, attributes, namespaces, text, CDATA; comments, PIs and DOCTYPE dropped.
/// Custom entities are refused (no expansion, so no "billion laughs").
pub fn parse_xml(bytes: &[u8]) -> Result<Element, String> {
    let text: String = if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let le = bytes[0] == 0xFF;
        let u: Vec<u16> = bytes[2..].chunks(2).filter(|c| c.len() == 2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes).to_vec()).map_err(|_| "ParseError: not well-formed (invalid token)".to_string())?
    };
    let s = text.as_str();
    let mut stack: Vec<(Element, Vec<(String, String)>)> = vec![];
    let mut root: Option<Element> = None;
    let mut ns_stack: Vec<HashMap<String, String>> = vec![HashMap::from([("xml".to_string(), "http://www.w3.org/XML/1998/namespace".to_string())])];
    let mut i = 0;
    let add_text = |stack: &mut Vec<(Element, Vec<(String, String)>)>, t: &str| {
        if t.is_empty() {
            return;
        }
        if let Some((top, _)) = stack.last_mut() {
            match top.children.last_mut() {
                Some(last) => last.tail.get_or_insert_with(String::new).push_str(t),
                None => top.text.get_or_insert_with(String::new).push_str(t),
            }
        }
    };
    let resolve = |ns: &[HashMap<String, String>], name: &str, is_attr: bool| -> Result<String, String> {
        let lookup = |p: &str| ns.iter().rev().find_map(|m| m.get(p).cloned());
        match name.split_once(':') {
            Some((p, l)) => lookup(p).map(|u| format!("{{{u}}}{l}")).ok_or_else(|| format!("ParseError: unbound prefix {p}")),
            None if is_attr => Ok(name.to_string()),
            None => Ok(match lookup("") { Some(u) if !u.is_empty() => format!("{{{u}}}{name}"), _ => name.to_string() }),
        }
    };
    while i < s.len() {
        let Some(lt) = s[i..].find('<').map(|x| x + i) else {
            add_text(&mut stack, &unescape(&s[i..])?);
            break;
        };
        if lt > i {
            let t = unescape(&s[i..lt])?;
            if !stack.is_empty() {
                add_text(&mut stack, &t);
            }
        }
        let r = &s[lt..];
        if r.starts_with("<!--") {
            i = lt + r.find("-->").ok_or("ParseError: unclosed comment")? + 3;
        } else if r.starts_with("<![CDATA[") {
            let e = r.find("]]>").ok_or("ParseError: unclosed CDATA")?;
            add_text(&mut stack, &r[9..e]);
            i = lt + e + 3;
        } else if r.starts_with("<?") {
            i = lt + r.find("?>").ok_or("ParseError: unclosed PI")? + 2;
        } else if r.starts_with("<!") {
            // DOCTYPE (with an internal subset in brackets)
            let mut depth = 0;
            let mut end = None;
            for (k, c) in r.char_indices() {
                match c {
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    '>' if depth == 0 => {
                        end = Some(k);
                        break;
                    }
                    _ => {}
                }
            }
            i = lt + end.ok_or("ParseError: unclosed DOCTYPE")? + 1;
        } else if r.starts_with("</") {
            let e = r.find('>').ok_or("ParseError: unclosed end tag")?;
            let (el, _) = stack.pop().ok_or("ParseError: unexpected end tag")?;
            ns_stack.pop();
            match stack.last_mut() {
                Some((p, _)) => p.children.push(el),
                None => root = Some(el),
            }
            i = lt + e + 1;
        } else {
            // start tag: name, attributes (quotes may hold '>')
            let mut k = 1;
            let b = r.as_bytes();
            let mut q = 0u8;
            while k < b.len() {
                let c = b[k];
                if q != 0 {
                    if c == q {
                        q = 0;
                    }
                } else if c == b'"' || c == b'\'' {
                    q = c;
                } else if c == b'>' {
                    break;
                }
                k += 1;
            }
            if k >= b.len() {
                return Err("ParseError: unclosed start tag".into());
            }
            let inner = &r[1..k];
            let self_close = inner.ends_with('/');
            let inner = inner.strip_suffix('/').unwrap_or(inner);
            let name_end = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
            let name = &inner[..name_end];
            let mut raw_attrs = vec![];
            let mut a = inner[name_end..].trim_start();
            while !a.is_empty() {
                let eq = a.find('=').ok_or("ParseError: attribute without value")?;
                let an = a[..eq].trim().to_string();
                let v = a[eq + 1..].trim_start();
                let qc = v.chars().next().ok_or("ParseError: attribute value")?;
                if qc != '"' && qc != '\'' {
                    return Err("ParseError: unquoted attribute value".into());
                }
                let after_q = v.strip_prefix(qc).ok_or("ParseError: attribute value")?;
                let ve = after_q.find(qc).ok_or("ParseError: unclosed attribute value")?;
                raw_attrs.push((an, unescape(&after_q[..ve])?));
                a = after_q[ve + qc.len_utf8()..].trim_start();
            }
            let mut scope = HashMap::new();
            for (k2, v) in &raw_attrs {
                if k2 == "xmlns" {
                    scope.insert(String::new(), v.clone());
                } else if let Some(p) = k2.strip_prefix("xmlns:") {
                    scope.insert(p.to_string(), v.clone());
                }
            }
            ns_stack.push(scope);
            let mut el = Element { tag: resolve(&ns_stack, name, false)?, ..Default::default() };
            for (k2, v) in raw_attrs.iter().filter(|(k2, _)| k2 != "xmlns" && !k2.starts_with("xmlns:")) {
                el.attrib.push((resolve(&ns_stack, k2, true)?, v.clone()));
            }
            if self_close {
                ns_stack.pop();
                match stack.last_mut() {
                    Some((p, _)) => p.children.push(el),
                    None => root = Some(el),
                }
            } else {
                if stack.len() >= MAX_XML_DEPTH {
                    return Err(format!("ParseError: Excessive depth in document: {MAX_XML_DEPTH}"));
                }
                stack.push((el, raw_attrs));
            }
            i = lt + k + 1;
        }
    }
    if !stack.is_empty() {
        return Err("ParseError: no element found".into());
    }
    root.ok_or_else(|| "ParseError: no element found".into())
}

// ---------------------------------------------------------------- SHA-256

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.hex()
}

pub struct Sha256 {
    state: [u32; 8],
    buf: Vec<u8>,
    len: u64,
}

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be,
    0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa,
    0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85,
    0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
    0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f,
    0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self { state: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], buf: vec![], len: 0 }
    }
    fn block(&mut self, b: &[u8]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b2, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let mj = (a & b2) ^ (a & c) ^ (b2 & c);
            let t2 = s0.wrapping_add(mj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b2;
            b2 = a;
            a = t1.wrapping_add(t2);
        }
        for (s, v) in self.state.iter_mut().zip([a, b2, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
    pub fn update(&mut self, data: &[u8]) {
        self.len += data.len() as u64;
        self.buf.extend_from_slice(data);
        let n = self.buf.len() / 64 * 64;
        let full: Vec<u8> = self.buf.drain(..n).collect();
        for b in full.chunks(64) {
            self.block(b);
        }
    }
    pub fn hex(mut self) -> String {
        let bits = self.len.wrapping_mul(8);
        let mut pad = vec![0x80u8];
        while (self.buf.len() + pad.len()) % 64 != 56 {
            pad.push(0);
        }
        pad.extend_from_slice(&bits.to_be_bytes());
        let mut tail = std::mem::take(&mut self.buf);
        tail.extend(pad);
        for b in tail.chunks(64) {
            self.block(b);
        }
        self.state.iter().map(|x| format!("{x:08x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hashes_and_xml() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_hex(&vec![b'a'; 1000]), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
        assert_eq!(crate::index::md5_hex(b"The quick brown fox jumps over the lazy dog"), "9e107d9d372bb6826bd81d3542a419d6");
        let x = parse_xml(br#"<?xml version="1.0"?><!-- c --><w:doc xmlns:w="urn:w" a="1"><w:p>Hi &amp; <w:t x='>'>bye</w:t>tail</w:p><e/><![CDATA[<raw>]]></w:doc>"#).unwrap();
        assert_eq!(x.tag, "{urn:w}doc");
        assert_eq!(x.get("a"), Some("1"));
        assert_eq!(x.itertext(), vec!["Hi & ", "bye", "tail", "<raw>"]);
        assert_eq!(x.find("{urn:w}p/{urn:w}t").unwrap().get("x"), Some(">"));
        assert!(parse_xml(b"<a>&bomb;</a>").is_err());
    }

    /// Fix SA-X1: nesting deeper than MAX_XML_DEPTH is refused before any recursive walk or drop (libxml2's 256).
    #[test]
    fn xml_depth_is_bounded() {
        let nest = |n: usize| format!("{}x{}", "<a>".repeat(n), "</a>".repeat(n)).into_bytes();
        let ok = parse_xml(&nest(MAX_XML_DEPTH)).unwrap();
        assert_eq!(ok.itertext(), vec!["x"]);
        let e = parse_xml(&nest(1_000_000)).err().unwrap();
        assert!(e.contains("Excessive depth"), "{e}");
    }
}
