//! Python urllib.parse behaviour the web tools rely on: urlsplit / urlunsplit / urljoin / parse_qsl / urlencode, on
//! raw strings (no normalisation, as Python leaves the text as written).

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Split {
    pub scheme: String,
    pub netloc: String,
    pub path: String,
    pub query: String,
    pub fragment: String,
}

fn scheme_chars(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.'
}

pub fn urlsplit(url: &str) -> Split {
    // CPython strips leading C0 control/space and removes tab/CR/LF anywhere
    let url: String = url.trim_start_matches(|c: char| (c as u32) <= 0x20).chars().filter(|c| !matches!(c, '\t' | '\r' | '\n')).collect();
    let mut s = Split::default();
    let mut rest = url.as_str();
    if let Some(i) = rest.find(':') {
        let sch = &rest[..i];
        if !sch.is_empty() && sch.chars().next().unwrap().is_ascii_alphabetic() && sch.chars().all(scheme_chars) {
            s.scheme = sch.to_lowercase();
            rest = &rest[i + 1..];
        }
    }
    if let Some(r) = rest.strip_prefix("//") {
        // P3-07/P3-08: treat backslash as authority terminator too to prevent URL authority confusion
        let end = r.find(['/', '\\', '?', '#']).unwrap_or(r.len());
        s.netloc = r[..end].to_string();
        rest = &r[end..];
    }
    if let Some(i) = rest.find('#') {
        s.fragment = rest[i + 1..].to_string();
        rest = &rest[..i];
    }
    if let Some(i) = rest.find('?') {
        s.query = rest[i + 1..].to_string();
        rest = &rest[..i];
    }
    s.path = rest.to_string();
    s
}

impl Split {
    fn hostinfo(&self) -> &str {
        self.netloc.rsplit_once('@').map(|(_, h)| h).unwrap_or(&self.netloc)
    }

    /// .hostname: lowercased, brackets dropped; None when empty.
    pub fn hostname(&self) -> Option<String> {
        let h = self.hostinfo();
        let host = if let Some(r) = h.strip_prefix('[') {
            r.split(']').next().unwrap_or("").to_string()
        } else {
            h.split(':').next().unwrap_or("").to_string()
        };
        let host = host.split('%').next().unwrap_or("").to_lowercase();
        if host.is_empty() { None } else { Some(host) }
    }

    pub fn port(&self) -> Option<u16> {
        let h = self.hostinfo();
        let after = if h.starts_with('[') { h.split_once("]:").map(|(_, p)| p) } else { h.split_once(':').map(|(_, p)| p) };
        after.and_then(|p| p.parse().ok())
    }

    pub fn username(&self) -> Option<String> {
        self.netloc.rsplit_once('@').map(|(u, _)| u.split(':').next().unwrap_or("").to_string())
    }

    pub fn password(&self) -> Option<String> {
        self.netloc.rsplit_once('@').and_then(|(u, _)| u.split_once(':').map(|(_, p)| p.to_string()))
    }
}

pub fn urlunsplit(s: &Split) -> String {
    let mut url = s.path.clone();
    if !s.netloc.is_empty() || (!s.scheme.is_empty() && matches!(s.scheme.as_str(), "http" | "https" | "ftp" | "file") && url.starts_with("//")) {
        if !url.is_empty() && !url.starts_with('/') {
            url = format!("/{url}");
        }
        url = format!("//{}{url}", s.netloc);
    }
    if !s.scheme.is_empty() {
        url = format!("{}:{url}", s.scheme);
    }
    if !s.query.is_empty() {
        url = format!("{url}?{}", s.query);
    }
    if !s.fragment.is_empty() {
        url = format!("{url}#{}", s.fragment);
    }
    url
}

fn remove_dot_segments(path: &str) -> String {
    let segs: Vec<&str> = path.split('/').collect();
    let mut out: Vec<&str> = vec![];
    for (i, s) in segs.iter().enumerate() {
        let last = i == segs.len() - 1;
        match *s {
            "." => {
                if last {
                    out.push("");
                }
            }
            ".." => {
                if out.len() > 1 {
                    out.pop();
                }
                if last {
                    out.push("");
                }
            }
            other => out.push(other),
        }
    }
    let mut r = out.join("/");
    if path.starts_with('/') && !r.starts_with('/') {
        r = format!("/{r}");
    }
    r
}

/// urllib.parse.urljoin for http(s) bases (RFC 3986 resolution, Python's handling of empty parts).
pub fn urljoin(base: &str, url: &str) -> String {
    if base.is_empty() {
        return url.to_string();
    }
    if url.is_empty() {
        return base.to_string();
    }
    let b = urlsplit(base);
    let u = urlsplit(url);
    let scheme = if u.scheme.is_empty() { b.scheme.clone() } else { u.scheme.clone() };
    if scheme != b.scheme || !matches!(scheme.as_str(), "http" | "https" | "ftp" | "file" | "") {
        return url.to_string();
    }
    if !u.netloc.is_empty() {
        return urlunsplit(&Split { scheme, path: remove_dot_segments(&u.path), ..u });
    }
    if u.path.is_empty() {
        let query = if u.query.is_empty() { b.query.clone() } else { u.query.clone() };
        return urlunsplit(&Split { scheme, netloc: b.netloc.clone(), path: b.path.clone(), query, fragment: u.fragment });
    }
    let merged = if u.path.starts_with('/') {
        u.path.clone()
    } else {
        let dir = match b.path.rfind('/') { Some(i) => &b.path[..=i], None => "/" };
        let dir = if b.path.is_empty() && !b.netloc.is_empty() { "/" } else { dir };
        format!("{dir}{}", u.path)
    };
    urlunsplit(&Split { scheme, netloc: b.netloc, path: remove_dot_segments(&merged), query: u.query, fragment: u.fragment })
}

fn unquote_plus(s: &str) -> String {
    let b = s.replace('+', " ").into_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = ((b[i + 1] as char).to_digit(16), (b[i + 2] as char).to_digit(16)) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// parse_qsl(query, keep_blank_values=False): pairs split on '&', '+' and %XX decoded, blank values dropped.
pub fn parse_qsl(q: &str) -> Vec<(String, String)> {
    q.split('&').filter_map(|nv| {
        let (n, v) = nv.split_once('=')?;
        if v.is_empty() {
            return None;
        }
        Some((unquote_plus(n), unquote_plus(v)))
    }).collect()
}

/// urlencode({k: v}) with quote_plus.
pub fn urlencode(pairs: &[(&str, &str)]) -> String {
    let q = |s: &str| -> String {
        s.bytes().map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        }).collect()
    };
    pairs.iter().map(|(k, v)| format!("{}={}", q(k), q(v))).collect::<Vec<_>>().join("&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_like_python() {
        let b = "https://site.example/dir/page.html";
        assert_eq!(urljoin(b, "/x"), "https://site.example/x");
        assert_eq!(urljoin(b, "a.png"), "https://site.example/dir/a.png");
        assert_eq!(urljoin(b, "../up"), "https://site.example/up");
        assert_eq!(urljoin(b, "https://e.com/a"), "https://e.com/a");
        assert_eq!(urljoin(b, "//cdn.x/y"), "https://cdn.x/y");
        assert_eq!(urljoin(b, "?q=1"), "https://site.example/dir/page.html?q=1");
        assert_eq!(urljoin(b, "#f"), "https://site.example/dir/page.html#f");
        assert_eq!(urljoin("https://h.org", "p"), "https://h.org/p");
    }

    #[test]
    fn split_like_python() {
        let s = urlsplit("https://User:pw@EXAMPLE.com.:8443/p?a=1#f");
        assert_eq!((s.scheme.as_str(), s.netloc.as_str(), s.path.as_str(), s.query.as_str(), s.fragment.as_str()),
                   ("https", "User:pw@EXAMPLE.com.:8443", "/p", "a=1", "f"));
        assert_eq!(s.hostname().as_deref(), Some("example.com."));
        assert_eq!(s.port(), Some(8443));
        assert_eq!((s.username().as_deref(), s.password().as_deref()), (Some("User"), Some("pw")));
        assert_eq!(urlsplit("https://[::1]:80/").hostname().as_deref(), Some("::1"));
        assert_eq!(parse_qsl("a=1&b=&c&d=x+y%21"), vec![("a".into(), "1".into()), ("d".into(), "x y!".into())]);
    }
}
