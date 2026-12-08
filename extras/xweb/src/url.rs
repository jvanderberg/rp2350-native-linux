// SPDX-License-Identifier: MIT
//! URLs: parsing, resolving relative references, and form encoding.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Url {
    /// "http", "https", "about" or "data"
    pub scheme: String,
    /// Lower case; empty for about: and data:
    pub host: String,
    pub port: u16,
    /// The path and query, starting with '/' (for about: and data:, the
    /// rest of the URL after the colon)
    pub path: String,
    /// Without the '#'
    pub fragment: Option<String>,
}

impl Url {
    /// Its strings no bigger than what they hold.
    pub fn shrink(&mut self) {
        self.scheme.shrink_to_fit();
        self.host.shrink_to_fit();
        self.path.shrink_to_fit();
        if let Some(f) = &mut self.fragment {
            f.shrink_to_fit();
        }
    }

    /// An absolute URL, or None.
    pub fn parse(s: &str) -> Option<Url> {
        let s = s.trim();
        let colon = s.find(':')?;
        let scheme = s[..colon].to_ascii_lowercase();
        if scheme.is_empty()
            || !scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        {
            return None;
        }
        let rest = &s[colon + 1..];
        match scheme.as_str() {
            "about" | "data" => Some(Url {
                scheme,
                host: String::new(),
                port: 0,
                path: rest.to_string(),
                fragment: None,
            }),
            "http" | "https" => {
                let rest = rest.strip_prefix("//")?;
                let (rest, fragment) = match rest.find('#') {
                    Some(i) => (&rest[..i], Some(rest[i + 1..].to_string())),
                    None => (rest, None),
                };
                let end = rest.find(['/', '?']).unwrap_or(rest.len());
                let mut auth = &rest[..end];
                if let Some(at) = auth.rfind('@') {
                    auth = &auth[at + 1..]; // user:password@ is dropped
                }
                let default = if scheme == "https" { 443 } else { 80 };
                let (host, port) = split_host_port(auth, default)?;
                if host.is_empty() {
                    return None;
                }
                let mut path = rest[end..].to_string();
                if !path.starts_with('/') {
                    path.insert(0, '/');
                }
                Some(Url {
                    scheme,
                    host,
                    port,
                    path: clean_path(&path),
                    fragment,
                })
            }
            _ => None,
        }
    }

    pub fn is_http(&self) -> bool {
        self.scheme == "http" || self.scheme == "https"
    }

    /// Resolve a reference found in a page against this URL. None for
    /// javascript:, mailto: and other schemes the browser can't open.
    pub fn join(&self, r: &str) -> Option<Url> {
        let r = r.trim_matches(|c: char| c.is_ascii_whitespace());
        let r: String = r
            .chars()
            .filter(|&c| c != '\n' && c != '\r' && c != '\t')
            .collect();
        if r.is_empty() {
            let mut u = self.clone();
            u.fragment = None;
            return Some(u);
        }
        // a scheme?
        if let Some(colon) = r.find(':') {
            let sch = &r[..colon];
            if !sch.is_empty()
                && sch.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && sch
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
            {
                return Url::parse(&r);
            }
        }
        if !self.is_http() {
            return None;
        }
        if let Some(rest) = r.strip_prefix("//") {
            return Url::parse(&format!("{}://{}", self.scheme, rest));
        }
        let mut u = self.clone();
        u.fragment = None;
        if let Some(f) = r.strip_prefix('#') {
            u.fragment = Some(f.to_string());
            return Some(u);
        }
        let (r, frag) = match r.find('#') {
            Some(i) => (&r[..i], Some(r[i + 1..].to_string())),
            None => (&r[..], None),
        };
        u.fragment = frag;
        if r.starts_with('?') {
            let base = u.path.split('?').next().unwrap_or("/").to_string();
            u.path = base + r;
        } else if r.starts_with('/') {
            u.path = clean_path(r);
        } else {
            let base = u.path.split('?').next().unwrap_or("/");
            let dir = &base[..base.rfind('/').map_or(0, |i| i + 1)];
            u.path = clean_path(&format!("{dir}{r}"));
        }
        Some(u)
    }

    /// Host and port as a request's Host header gives them.
    pub fn host_header(&self) -> String {
        let default = if self.scheme == "https" { 443 } else { 80 };
        let h = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == default {
            h
        } else {
            format!("{h}:{}", self.port)
        }
    }

    /// The URL without its fragment, for history and caching.
    pub fn without_fragment(&self) -> Url {
        let mut u = self.clone();
        u.fragment = None;
        u
    }

    /// The path, with anything that isn't allowed in a request line escaped.
    pub fn request_path(&self) -> String {
        let mut out = String::new();
        for b in self.path.bytes() {
            if b <= b' ' || b >= 0x7f || b == b'"' || b == b'<' || b == b'>' || b == b'`' {
                out.push_str(&format!("%{b:02X}"));
            } else {
                out.push(b as char);
            }
        }
        out
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if !self.is_http() {
            return write!(f, "{}:{}", self.scheme, self.path);
        }
        write!(f, "{}://{}{}", self.scheme, self.host_header(), self.path)?;
        if let Some(fr) = &self.fragment {
            write!(f, "#{fr}")?;
        }
        Ok(())
    }
}

fn split_host_port(auth: &str, default: u16) -> Option<(String, u16)> {
    if let Some(rest) = auth.strip_prefix('[') {
        let close = rest.find(']')?;
        let host = rest[..close].to_ascii_lowercase();
        let port = match rest[close + 1..].strip_prefix(':') {
            Some(p) if !p.is_empty() => p.parse().ok()?,
            _ => default,
        };
        return Some((host, port));
    }
    match auth.rfind(':') {
        Some(i) => {
            let p = &auth[i + 1..];
            let port = if p.is_empty() {
                default
            } else {
                p.parse().ok()?
            };
            Some((auth[..i].to_ascii_lowercase(), port))
        }
        None => Some((auth.to_ascii_lowercase(), default)),
    }
}

/// Remove "." and ".." segments from a path (with an optional query).
fn clean_path(p: &str) -> String {
    let (path, query) = match p.find('?') {
        Some(i) => (&p[..i], &p[i..]),
        None => (p, ""),
    };
    let mut out: Vec<&str> = Vec::new();
    let segs: Vec<&str> = path.split('/').collect();
    let n = segs.len();
    for (i, s) in segs.iter().enumerate() {
        match *s {
            "." => {
                if i == n - 1 {
                    out.push("");
                }
            }
            ".." => {
                if out.len() > 1 {
                    out.pop();
                }
                if i == n - 1 {
                    out.push("");
                }
            }
            _ => out.push(s),
        }
    }
    let mut s = out.join("/");
    if !s.starts_with('/') {
        s.insert(0, '/');
    }
    s + query
}

/// application/x-www-form-urlencoded
pub fn form_encode(pairs: &[(String, String)]) -> String {
    let mut out = String::new();
    for (i, (k, v)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push('&');
        }
        enc(&mut out, k);
        out.push('=');
        enc(&mut out, v);
    }
    out
}

fn enc(out: &mut String, s: &str) {
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
}

/// Percent-decoding, for data: URLs.
pub fn percent_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 3 <= b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// What the address bar makes of what was typed: a URL, or a search.
pub fn from_address_bar(s: &str) -> Option<Url> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(u) = Url::parse(s) {
        if u.is_http() || u.scheme == "about" || u.scheme == "data" {
            return Some(u);
        }
    }
    let looks_like_host =
        !s.contains(' ') && (s.contains('.') || s.starts_with("localhost")) && !s.starts_with('.');
    if looks_like_host {
        return Url::parse(&format!("https://{s}"));
    }
    Url::parse(&format!(
        "https://lite.duckduckgo.com/lite/?{}",
        form_encode(&[("q".into(), s.into())])
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_join() {
        let u = Url::parse("https://Example.com:8443/a/b/c.html?x=1#top").unwrap();
        assert_eq!(u.host, "example.com");
        assert_eq!(u.port, 8443);
        assert_eq!(u.path, "/a/b/c.html?x=1");
        assert_eq!(u.fragment.as_deref(), Some("top"));
        assert_eq!(
            u.join("d.png").unwrap().to_string(),
            "https://example.com:8443/a/b/d.png"
        );
        assert_eq!(u.join("../d").unwrap().path, "/a/d");
        assert_eq!(u.join("/z?q").unwrap().path, "/z?q");
        assert_eq!(u.join("?y=2").unwrap().path, "/a/b/c.html?y=2");
        assert_eq!(
            u.join("//other.org/p").unwrap().to_string(),
            "https://other.org/p"
        );
        assert_eq!(u.join("#s").unwrap().fragment.as_deref(), Some("s"));
        assert!(u.join("javascript:void(0)").is_none());
        assert_eq!(Url::parse("http://h").unwrap().path, "/");
        assert_eq!(Url::parse("http://h?q=1").unwrap().path, "/?q=1");
        assert_eq!(Url::parse("http://h/a/./b/../c/").unwrap().path, "/a/c/");
    }

    #[test]
    fn address_bar() {
        assert_eq!(
            from_address_bar("example.com").unwrap().to_string(),
            "https://example.com/"
        );
        assert_eq!(
            from_address_bar("rust lang").unwrap().host,
            "lite.duckduckgo.com"
        );
        assert_eq!(
            from_address_bar("http://x.org/a b").unwrap().request_path(),
            "/a%20b"
        );
    }
}
