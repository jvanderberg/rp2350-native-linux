// SPDX-License-Identifier: MIT
//! HTML to a `Doc`. A forgiving tokenizer, and a builder that keeps a stack
//! of open elements and applies the browser's own fixed stylesheet: there's
//! no CSS and no JavaScript. Scripts, styles, SVG and the like are skipped,
//! `<noscript>` is shown, elements marked hidden (the `hidden` attribute or
//! an inline `display:none`) are left out.
//!
//! The X server's core fonts are Latin-1, so text is mapped to it here:
//! typographic quotes and dashes become ASCII, accented letters outside
//! Latin-1 lose their accents, and anything else shows as '?'.

use crate::doc::*;
use crate::url::Url;

// ---------------------------------------------------------------- charset

/// Bytes to text, by the charset the server named, or the page's <meta>,
/// or UTF-8 if the bytes are valid UTF-8, else Windows-1252.
/// Takes the bytes, so a UTF-8 page isn't copied.
pub fn decode(bytes: Vec<u8>, content_type: Option<&str>) -> String {
    let named = content_type
        .and_then(charset_param)
        .or_else(|| sniff_meta_charset(&bytes));
    let utf8 = match named.as_deref() {
        Some("utf-8") | Some("utf8") => true,
        Some(_) => false,
        // valid, or only cut off in the middle of a character
        None => std::str::from_utf8(&bytes).map_or_else(|e| e.error_len().is_none(), |_| true),
    };
    if !utf8 {
        return bytes.iter().map(|&b| cp1252(b)).collect();
    }
    match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => {
            let ue = e.utf8_error();
            let mut b = e.into_bytes();
            if ue.error_len().is_none() {
                // a page cut at the size limit, mid-character
                b.truncate(ue.valid_up_to());
                String::from_utf8(b).unwrap_or_default()
            } else {
                String::from_utf8_lossy(&b).into_owned()
            }
        }
    }
}

fn charset_param(ct: &str) -> Option<String> {
    let l = ct.to_ascii_lowercase();
    let i = l.find("charset=")?;
    let v = l[i + 8..].trim_matches(|c| c == '"' || c == '\'' || c == ' ');
    let v = v.split([';', ' ', '"', '\'']).next()?;
    (!v.is_empty()).then(|| v.to_string())
}

fn sniff_meta_charset(b: &[u8]) -> Option<String> {
    let head = String::from_utf8_lossy(&b[..b.len().min(2048)]).to_ascii_lowercase();
    let i = head.find("charset=")?;
    let v = head[i + 8..].trim_start_matches(['"', '\'']);
    let end = v
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(v.len());
    Some(v[..end].to_string())
}

fn cp1252(b: u8) -> char {
    const HI: [u16; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160,
        0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013,
        0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    if (0x80..0xA0).contains(&b) {
        char::from_u32(HI[(b - 0x80) as usize] as u32).unwrap_or('?')
    } else {
        b as char
    }
}

// ------------------------------------------------------------- Latin-1

const LATIN_EXT_A: &[u8; 128] = b"AaAaAaCcCcCcCcDdDdEeEeEeEeEeGgGgGgGgHhHhIiIiIiIiIiIiJjKkkLlLlLlLlLlNnNnNnnNnOoOoOoOoRrRrRrSsSsSsSsTtTtTtUuUuUuUuUuUuWwYyYZzZzZzs";

/// Append c to s as Latin-1 text the core fonts can show.
pub fn push_latin1(s: &mut String, c: char) {
    let u = c as u32;
    if u < 0x80 || (0xA0..0x100).contains(&u) {
        s.push(c);
        return;
    }
    if (0x100..0x180).contains(&u) {
        s.push(LATIN_EXT_A[(u - 0x100) as usize] as char);
        return;
    }
    let r: &str = match u {
        0x80..=0x9F => "",
        0x2018 | 0x2019 | 0x201A | 0x201B | 0x2032 | 0x02BC | 0x2039 | 0x203A => "'",
        0x201C | 0x201D | 0x201E | 0x201F | 0x2033 | 0x00AB => "\"",
        0x2010 | 0x2011 | 0x2012 | 0x2013 | 0x2212 | 0x2043 => "-",
        0x2014 | 0x2015 => "--",
        0x2026 => "...",
        0x2022 | 0x25CF | 0x2219 | 0x22C5 | 0x30FB => "\u{B7}",
        0x2000..=0x200A | 0x202F | 0x205F | 0x3000 => " ",
        0x200B..=0x200D | 0x2060 | 0xFEFF | 0x00AD | 0x0300..=0x036F | 0xFE0E | 0xFE0F => "",
        0x20AC => "EUR",
        0x2122 => "(TM)",
        0x2190 => "<-",
        0x2192 => "->",
        0x2191 => "^",
        0x2193 => "v",
        0x2194 => "<->",
        0x21D2 => "=>",
        0x2264 => "<=",
        0x2265 => ">=",
        0x2260 => "!=",
        0x2248 | 0x223C => "~",
        0x2116 => "No.",
        0x2020 => "+",
        0x2021 => "++",
        0x2030 => "0/00",
        0x2044 | 0x2215 => "/",
        0x02C6 => "^",
        0x02DC => "~",
        0x0192 => "f",
        0xFB01 => "fi",
        0xFB02 => "fl",
        0x2713 | 0x2714 => "v",
        0x2715..=0x2718 => "x",
        0x25B2 | 0x25B4 => "^",
        0x25BC | 0x25BE => "v",
        0x25B6 | 0x25B8 | 0x25BA => ">",
        0x25C0 | 0x25C2 | 0x25C4 => "<",
        0x2605 | 0x2606 => "*",
        0x00A0 => "\u{A0}",
        _ => "?",
    };
    s.push_str(r);
}

// ------------------------------------------------------------- entities

fn entity(name: &str) -> Option<char> {
    let c = match name {
        "amp" | "AMP" => '&',
        "lt" | "LT" => '<',
        "gt" | "GT" => '>',
        "quot" | "QUOT" => '"',
        "apos" => '\'',
        "nbsp" => '\u{A0}',
        "copy" | "COPY" => '\u{A9}',
        "reg" | "REG" => '\u{AE}',
        "trade" => '\u{2122}',
        "hellip" | "mldr" => '\u{2026}',
        "mdash" => '\u{2014}',
        "ndash" => '\u{2013}',
        "lsquo" => '\u{2018}',
        "rsquo" | "rsquor" => '\u{2019}',
        "sbquo" => '\u{201A}',
        "ldquo" => '\u{201C}',
        "rdquo" => '\u{201D}',
        "bdquo" => '\u{201E}',
        "laquo" => '\u{AB}',
        "raquo" => '\u{BB}',
        "lsaquo" => '\u{2039}',
        "rsaquo" => '\u{203A}',
        "bull" => '\u{2022}',
        "middot" | "centerdot" => '\u{B7}',
        "times" => '\u{D7}',
        "divide" => '\u{F7}',
        "deg" => '\u{B0}',
        "plusmn" => '\u{B1}',
        "micro" => '\u{B5}',
        "para" => '\u{B6}',
        "sect" => '\u{A7}',
        "cent" => '\u{A2}',
        "pound" => '\u{A3}',
        "yen" => '\u{A5}',
        "euro" => '\u{20AC}',
        "curren" => '\u{A4}',
        "iexcl" => '\u{A1}',
        "iquest" => '\u{BF}',
        "shy" => '\u{AD}',
        "ordf" => '\u{AA}',
        "ordm" => '\u{BA}',
        "frac12" => '\u{BD}',
        "frac14" => '\u{BC}',
        "frac34" => '\u{BE}',
        "sup1" => '\u{B9}',
        "sup2" => '\u{B2}',
        "sup3" => '\u{B3}',
        "acute" => '\u{B4}',
        "uml" => '\u{A8}',
        "cedil" => '\u{B8}',
        "macr" => '\u{AF}',
        "not" => '\u{AC}',
        "brvbar" => '\u{A6}',
        "larr" => '\u{2190}',
        "rarr" => '\u{2192}',
        "uarr" => '\u{2191}',
        "darr" => '\u{2193}',
        "harr" => '\u{2194}',
        "rArr" => '\u{21D2}',
        "le" => '\u{2264}',
        "ge" => '\u{2265}',
        "ne" => '\u{2260}',
        "asymp" => '\u{2248}',
        "minus" => '\u{2212}',
        "dagger" => '\u{2020}',
        "Dagger" => '\u{2021}',
        "prime" => '\u{2032}',
        "Prime" => '\u{2033}',
        "thinsp" | "ensp" | "emsp" | "hairsp" => '\u{2009}',
        "zwj" | "zwnj" | "lrm" | "rlm" | "ZeroWidthSpace" => '\u{200B}',
        "szlig" => '\u{DF}',
        "check" | "checkmark" => '\u{2713}',
        "star" => '\u{2606}',
        "starf" => '\u{2605}',
        "hearts" => '?',
        "OElig" => '\u{152}',
        "oelig" => '\u{153}',
        "Scaron" => '\u{160}',
        "scaron" => '\u{161}',
        "Yuml" => '\u{178}',
        "fnof" => '\u{192}',
        "circ" => '\u{2C6}',
        "tilde" => '\u{2DC}',
        "permil" => '\u{2030}',
        "oline" => '\u{AF}',
        "frasl" => '\u{2044}',
        "infin" => '?',
        "AElig" => '\u{C6}',
        "aelig" => '\u{E6}',
        "ETH" => '\u{D0}',
        "eth" => '\u{F0}',
        "THORN" => '\u{DE}',
        "thorn" => '\u{FE}',
        "Oslash" => '\u{D8}',
        "oslash" => '\u{F8}',
        "Aring" => '\u{C5}',
        "aring" => '\u{E5}',
        "Ccedil" => '\u{C7}',
        "ccedil" => '\u{E7}',
        "Ntilde" => '\u{D1}',
        "ntilde" => '\u{F1}',
        _ => return accented(name),
    };
    Some(c)
}

/// &aacute; &Ouml; &egrave; and the rest of the Latin-1 letters
fn accented(name: &str) -> Option<char> {
    let (base, mark) = name.split_at(1.min(name.len()));
    let marks = ["grave", "acute", "circ", "tilde", "uml"];
    let m = marks.iter().position(|&x| x == mark)?;
    let table: &[(char, [u32; 5])] = &[
        ('A', [0xC0, 0xC1, 0xC2, 0xC3, 0xC4]),
        ('E', [0xC8, 0xC9, 0xCA, 0, 0xCB]),
        ('I', [0xCC, 0xCD, 0xCE, 0, 0xCF]),
        ('O', [0xD2, 0xD3, 0xD4, 0xD5, 0xD6]),
        ('U', [0xD9, 0xDA, 0xDB, 0, 0xDC]),
        ('Y', [0, 0xDD, 0, 0, 0x178]),
        ('N', [0, 0, 0, 0xD1, 0]),
    ];
    let b = base.chars().next()?;
    let (_, codes) = table.iter().find(|(c, _)| *c == b.to_ascii_uppercase())?;
    let mut v = codes[m];
    if v == 0 {
        return None;
    }
    if b.is_ascii_lowercase() {
        v = match v {
            0x178 => 0xFF,
            _ => v + 0x20,
        };
    }
    char::from_u32(v)
}

/// Replace character references in text.
pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let body = &rest[1..];
        let end = body
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
            .unwrap_or(body.len());
        let name = &body[..end];
        let semi = body[end..].starts_with(';');
        let ch = if let Some(num) = name.strip_prefix('#') {
            let v = if let Some(h) = num.strip_prefix(['x', 'X']) {
                u32::from_str_radix(h, 16).ok()
            } else {
                num.parse::<u32>().ok()
            };
            v.map(|v| match v {
                0x80..=0x9F => cp1252(v as u8),
                _ => char::from_u32(v).unwrap_or('?'),
            })
        } else if semi || matches!(name, "amp" | "lt" | "gt" | "quot" | "nbsp" | "copy" | "reg") {
            entity(name)
        } else {
            None
        };
        match ch {
            Some(c) if !name.is_empty() => {
                out.push(c);
                rest = &body[end + semi as usize..];
            }
            _ => {
                out.push('&');
                rest = body;
            }
        }
    }
    out.push_str(rest);
    out
}

// ------------------------------------------------------------- tokenizer

pub enum Token {
    Start {
        name: String,
        attrs: Vec<(String, String)>,
        self_closing: bool,
    },
    End {
        name: String,
    },
    Text(String),
}

pub struct Tokenizer<'a> {
    s: &'a str,
    pos: usize,
    /// After <script> and the like: everything up to the end tag is text
    raw: Option<String>,
}

impl<'a> Tokenizer<'a> {
    pub fn new(s: &'a str) -> Self {
        Tokenizer {
            s,
            pos: 0,
            raw: None,
        }
    }

    fn find_ci(&self, from: usize, needle: &str) -> Option<usize> {
        let hay = self.s.as_bytes();
        let n = needle.as_bytes();
        if hay.len() < n.len() {
            return None;
        }
        (from..=hay.len() - n.len()).find(|&i| hay[i..i + n.len()].eq_ignore_ascii_case(n))
    }
}

impl Iterator for Tokenizer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        let s = self.s;
        let b = s.as_bytes();
        if let Some(tag) = self.raw.take() {
            let end = self
                .find_ci(self.pos, &format!("</{tag}"))
                .unwrap_or(s.len());
            let text = &s[self.pos..end];
            self.pos = end;
            if tag == "title" || tag == "textarea" {
                return Some(Token::Text(decode_entities(text)));
            }
            return Some(Token::Text(String::new())); // script, style: dropped
        }
        loop {
            if self.pos >= b.len() {
                return None;
            }
            if b[self.pos] != b'<' {
                let end = s[self.pos..].find('<').map_or(s.len(), |i| self.pos + i);
                let text = decode_entities(&s[self.pos..end]);
                self.pos = end;
                return Some(Token::Text(text));
            }
            let p = self.pos + 1;
            if s[p..].starts_with("!--") {
                self.pos = s[p + 3..].find("-->").map_or(s.len(), |i| p + 3 + i + 3);
                continue;
            }
            if p < b.len() && (b[p] == b'!' || b[p] == b'?') {
                self.pos = s[p..].find('>').map_or(s.len(), |i| p + i + 1);
                continue;
            }
            if p < b.len() && b[p] == b'/' {
                let q = p + 1;
                if q < b.len() && b[q].is_ascii_alphabetic() {
                    let end = s[q..]
                        .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
                        .map_or(s.len(), |i| q + i);
                    let name = s[q..end].to_ascii_lowercase();
                    self.pos = s[end..].find('>').map_or(s.len(), |i| end + i + 1);
                    return Some(Token::End { name });
                }
                // "</>" or "</ ...": skip like a comment
                self.pos = s[p..].find('>').map_or(s.len(), |i| p + i + 1);
                continue;
            }
            if p < b.len() && b[p].is_ascii_alphabetic() {
                return Some(self.start_tag(p));
            }
            // a lone '<'
            self.pos += 1;
            return Some(Token::Text("<".into()));
        }
    }
}

impl Tokenizer<'_> {
    fn start_tag(&mut self, p: usize) -> Token {
        let s = self.s;
        let b = s.as_bytes();
        let mut i = p;
        while i < b.len() && !(b[i].is_ascii_whitespace() || b[i] == b'>' || b[i] == b'/') {
            i += 1;
        }
        let name = s[p..i].to_ascii_lowercase();
        let mut attrs = Vec::new();
        let mut self_closing = false;
        loop {
            while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
                if b[i] == b'/' {
                    self_closing = true;
                }
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            if b[i] == b'>' {
                i += 1;
                break;
            }
            self_closing = false;
            let ns = i;
            while i < b.len()
                && !(b[i].is_ascii_whitespace() || b[i] == b'=' || b[i] == b'>' || b[i] == b'/')
            {
                i += 1;
            }
            let an = s[ns..i].to_ascii_lowercase();
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            let mut val = String::new();
            if i < b.len() && b[i] == b'=' {
                i += 1;
                while i < b.len() && b[i].is_ascii_whitespace() {
                    i += 1;
                }
                if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                    let q = b[i];
                    let vs = i + 1;
                    let ve = b[vs..]
                        .iter()
                        .position(|&c| c == q)
                        .map_or(b.len(), |k| vs + k);
                    val = decode_entities(&s[vs..ve]);
                    i = (ve + 1).min(b.len());
                } else {
                    let vs = i;
                    while i < b.len() && !(b[i].is_ascii_whitespace() || b[i] == b'>') {
                        i += 1;
                    }
                    val = decode_entities(&s[vs..i]);
                }
            }
            if !an.is_empty() && attrs.len() < 64 {
                attrs.push((an, val));
            }
            if ns == i {
                i += 1; // stuck on something odd
            }
        }
        self.pos = i;
        if matches!(
            name.as_str(),
            "script" | "style" | "title" | "textarea" | "xmp" | "noembed" | "noframes"
        ) && !self_closing
        {
            self.raw = Some(name.clone());
        }
        Token::Start {
            name,
            attrs,
            self_closing,
        }
    }
}

// ------------------------------------------------------------- builder

#[derive(Clone)]
struct Ctx {
    style: Style,
    link: u32,
    pre: bool,
    indent: i32,
    align: Align,
    quote: bool,
    form: Option<u32>,
    list_depth: u8,
}

struct Open {
    tag: String,
    ctx: Ctx,
    block: bool,
    /// Pixels below the element when it ends
    margin: i32,
}

struct Builder {
    doc: Doc,
    base: Url,
    stack: Vec<Open>,
    root: Ctx,
    /// The block being filled, and its style, margin and marker
    items: Vec<Inline>,
    block_ctx: Option<Ctx>,
    block_space: i32,
    block_marker: Marker,
    /// For the next block: the margin above it, and its list marker
    space: i32,
    marker: Marker,
    /// A block element started or ended: the next content starts a new
    /// block. Lazy, so an empty <div> doesn't break a line.
    pending_break: bool,
    /// A table cell just started: a block at its start doesn't break the row
    cell_fresh: bool,
    /// Nothing shown yet in the current table row
    row_empty: bool,
    /// Anchors waiting for the next block's content
    anchors: Vec<u32>,
    last_space: bool,
    /// Inside <svg>, <select>... : (tag, depth)
    skip: Option<(String, u32)>,
    in_title: bool,
    textarea: Option<usize>,
    button: Option<usize>,
    select: Option<usize>,
    option: Option<(String, String, bool)>,
    /// Item counters of open lists (ol: Some(next number))
    lists: Vec<Option<u32>>,
    row_cells: Vec<u32>,
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr", "keygen", "frame", "basefont", "isindex",
];

const SKIP: &[&str] = &[
    "script", "style", "template", "svg", "math", "iframe", "object", "canvas", "video", "audio",
    "noembed", "noframes", "map", "datalist", "dialog",
];

/// (tag, pixels above and below)
fn block_margin(tag: &str) -> Option<i32> {
    Some(match tag {
        "p" | "pre" | "blockquote" | "figure" | "dl" | "fieldset" | "address" | "xmp"
        | "listing" | "plaintext" => 8,
        "h1" => 12,
        "h2" => 10,
        "h3" | "h4" => 8,
        "h5" | "h6" => 6,
        "ul" | "ol" | "menu" | "dir" | "table" | "form" | "details" => 6,
        "div" | "section" | "article" | "header" | "footer" | "nav" | "main" | "aside"
        | "center" | "li" | "dt" | "dd" | "tr" | "caption" | "figcaption" | "summary"
        | "legend" | "hgroup" | "body" | "html" | "frameset" | "search" | "tbody" | "thead"
        | "tfoot" | "option" | "optgroup" => 0,
        _ => return None,
    })
}

pub fn parse(text: &str, url: &Url) -> Doc {
    let root = Ctx {
        style: Style::NORMAL,
        link: 0,
        pre: false,
        indent: 0,
        align: Align::Left,
        quote: false,
        form: None,
        list_depth: 0,
    };
    let mut b = Builder {
        doc: Doc::empty(url.clone()),
        base: url.clone(),
        stack: Vec::new(),
        root,
        items: Vec::new(),
        block_ctx: None,
        block_space: 0,
        block_marker: Marker::None,
        space: 0,
        marker: Marker::None,
        pending_break: false,
        cell_fresh: false,
        row_empty: true,
        anchors: Vec::new(),
        last_space: true,
        skip: None,
        in_title: false,
        textarea: None,
        button: None,
        select: None,
        option: None,
        lists: Vec::new(),
        row_cells: Vec::new(),
    };
    let mut t = Tokenizer::new(text);
    let mut plaintext = false;
    for tok in t.by_ref() {
        match tok {
            Token::Text(s) => b.text(&s),
            Token::Start {
                name,
                attrs,
                self_closing,
            } => {
                if name == "plaintext" {
                    plaintext = true;
                    b.start(&name, &attrs, false);
                    break;
                }
                b.start(&name, &attrs, self_closing)
            }
            Token::End { name } => b.end(&name),
        }
    }
    if plaintext {
        b.text(&t.s[t.pos..]);
    }
    b.flush();
    let mut doc = b.doc;
    doc.title = doc.title.split_whitespace().collect::<Vec<_>>().join(" ");
    doc.shrink();
    doc
}

/// Plain text as a document: one preformatted block.
pub fn plain(text: &str, url: &Url) -> Doc {
    let mut d = Doc::empty(url.clone());
    let mut s = String::new();
    for c in text.chars() {
        if c != '\r' {
            push_latin1(&mut s, c);
        }
    }
    d.blocks.push(Block {
        indent: 0,
        space: 0,
        align: Align::Left,
        pre: true,
        quote: false,
        marker: Marker::None,
        items: vec![Inline::Text {
            text: s,
            style: Style::NORMAL.with(MONO),
            link: 0,
        }],
    });
    d
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn num_attr(attrs: &[(String, String)], name: &str) -> Option<i32> {
    let v = attr(attrs, name)?.trim();
    let v = v.strip_suffix("px").unwrap_or(v);
    if v.ends_with('%') {
        return None;
    }
    let d: String = v.chars().take_while(|c| c.is_ascii_digit()).collect();
    d.parse().ok().filter(|&n| n > 0 && n < 10000)
}

fn is_hidden(attrs: &[(String, String)]) -> bool {
    if attr(attrs, "hidden").is_some() {
        return true;
    }
    if let Some(st) = attr(attrs, "style") {
        let st: String = st
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        if st.contains("display:none") || st.contains("visibility:hidden") {
            return true;
        }
    }
    false
}

impl Builder {
    fn ctx(&self) -> Ctx {
        self.stack
            .last()
            .map_or_else(|| self.root.clone(), |o| o.ctx.clone())
    }

    fn resolve(&self, href: &str) -> Option<Url> {
        let u = self.base.join(href)?;
        (u.is_http() || u.scheme == "data").then_some(u)
    }

    fn add_link(&mut self, u: Url) -> u32 {
        self.doc.links.push(u.to_string().into_boxed_str());
        self.doc.links.len() as u32
    }

    fn add_anchor(&mut self, name: &str) {
        if name.is_empty() || self.skip.is_some() {
            return;
        }
        self.doc.anchors.push(name.to_string());
        self.anchors.push(self.doc.anchors.len() as u32 - 1);
    }

    /// A block boundary, with a margin, unless at the start of a table cell.
    fn brk(&mut self, margin: i32) {
        if self.cell_fresh {
            return;
        }
        self.pending_break = true;
        self.last_space = true;
        self.space = self.space.max(margin);
    }

    /// End the current block now.
    fn flush(&mut self) {
        self.pending_break = false;
        if self.items.is_empty() {
            return;
        }
        // trailing space
        if let Some(Inline::Text { text, .. }) = self.items.last_mut() {
            if text.ends_with(' ') && !self.block_ctx.as_ref().is_some_and(|c| c.pre) {
                text.pop();
            }
        }
        let ctx = self.block_ctx.take().unwrap_or_else(|| self.ctx());
        let items = std::mem::take(&mut self.items);
        self.doc.blocks.push(Block {
            indent: ctx.indent,
            space: self.block_space,
            align: ctx.align,
            pre: ctx.pre,
            quote: ctx.quote,
            marker: std::mem::replace(&mut self.block_marker, Marker::None),
            items,
        });
    }

    fn push_item(&mut self, it: Inline) {
        let ctx = self.ctx();
        self.push_item_ctx(it, &ctx);
    }

    /// Add to the current block, or start a new one.
    fn push_item_ctx(&mut self, it: Inline, ctx: &Ctx) {
        if self.pending_break {
            self.flush();
        }
        if self.items.is_empty() {
            self.block_ctx = Some(ctx.clone());
            self.block_space = std::mem::take(&mut self.space);
            self.block_marker = std::mem::replace(&mut self.marker, Marker::None);
        }
        for a in self.anchors.drain(..) {
            self.items.push(Inline::Anchor(a));
        }
        if !matches!(it, Inline::Gap) {
            self.cell_fresh = false;
            self.row_empty = false;
        }
        self.items.push(it);
    }

    fn text(&mut self, s: &str) {
        if self.in_title {
            self.doc.title.push_str(s);
            return;
        }
        if let Some(i) = self.textarea {
            for c in s.chars() {
                push_latin1(&mut self.doc.fields[i].value, c);
            }
            return;
        }
        if let Some(o) = self.option.as_mut() {
            o.0.push_str(s);
            return;
        }
        if self.skip.is_some() || self.select.is_some() || s.is_empty() {
            return;
        }
        if let Some(i) = self.button {
            let f = &mut self.doc.fields[i];
            for c in s.chars() {
                if c.is_whitespace() {
                    if !f.label.ends_with(' ') && !f.label.is_empty() {
                        f.label.push(' ');
                    }
                } else {
                    push_latin1(&mut f.label, c);
                }
            }
            return;
        }
        let ctx = self.ctx();
        let mut out = String::new();
        if ctx.pre {
            for c in s.chars() {
                match c {
                    '\r' => {}
                    '\t' => out.push_str("        "),
                    _ => push_latin1(&mut out, c),
                }
            }
            // a newline right after <pre> is dropped
            if (self.items.is_empty() || self.pending_break) && out.starts_with('\n') {
                out.remove(0);
            }
        } else {
            for c in s.chars() {
                if c.is_whitespace() && c != '\u{A0}' {
                    if !self.last_space {
                        out.push(' ');
                        self.last_space = true;
                    }
                } else {
                    let before = out.len();
                    push_latin1(&mut out, c);
                    if out.len() > before {
                        self.last_space = false;
                    }
                }
            }
        }
        if out.is_empty() {
            return;
        }
        if !self.pending_break {
            if let Some(Inline::Text { text, style, link }) = self.items.last_mut() {
                if *style == ctx.style && *link == ctx.link {
                    text.push_str(&out);
                    return;
                }
            }
        }
        self.push_item_ctx(
            Inline::Text {
                text: out,
                style: ctx.style,
                link: ctx.link,
            },
            &ctx,
        );
    }

    /// Close open elements down to and including stack[i].
    fn pop_to(&mut self, i: usize) {
        while self.stack.len() > i {
            let o = self.stack.pop().unwrap();
            self.closed(&o);
        }
    }

    fn closed(&mut self, o: &Open) {
        match o.tag.as_str() {
            "a" => {}
            "ul" | "ol" | "menu" | "dir" => {
                self.lists.pop();
            }
            "tr" => {
                self.row_cells.pop();
            }
            "form" => {}
            "q" => self.text("\""),
            _ => {}
        }
        if matches!(
            o.tag.as_str(),
            "td" | "th" | "tr" | "table" | "thead" | "tbody" | "tfoot"
        ) {
            self.cell_fresh = false;
        }
        if o.block {
            self.brk(o.margin);
        }
    }

    fn find_open(&self, tag: &str, stop_at: &[&str]) -> Option<usize> {
        for (i, o) in self.stack.iter().enumerate().rev() {
            if o.tag == tag {
                return Some(i);
            }
            if stop_at.contains(&o.tag.as_str()) {
                return None;
            }
        }
        None
    }

    fn start(&mut self, name: &str, attrs: &[(String, String)], self_closing: bool) {
        if let Some((tag, depth)) = self.skip.as_mut() {
            if tag == name && !VOID.contains(&name) && !self_closing {
                *depth += 1;
            }
            return;
        }
        // <select>'s options
        if let Some(sel) = self.select {
            match name {
                "option" => {
                    self.end_option();
                    let selected = attr(attrs, "selected").is_some();
                    let value = attr(attrs, "value").map(str::to_string);
                    self.option = Some((
                        String::new(),
                        value.unwrap_or_else(|| "\u{0}".into()),
                        selected,
                    ));
                    if let Some(v) = attr(attrs, "label") {
                        self.option.as_mut().unwrap().0 = v.to_string();
                    }
                }
                "optgroup" => self.end_option(),
                _ => {}
            }
            let _ = sel;
            return;
        }
        match name {
            "title" => {
                self.in_title = self.doc.title.is_empty();
                if !self.in_title {
                    self.skip = Some(("title".into(), 1));
                }
                return;
            }
            "base" => {
                if let Some(u) = attr(attrs, "href").and_then(|h| self.base.join(h)) {
                    self.base = u;
                }
                return;
            }
            "meta" => {
                if attr(attrs, "http-equiv").is_some_and(|v| v.eq_ignore_ascii_case("refresh")) {
                    if let Some(c) = attr(attrs, "content") {
                        let (secs, rest) = c.split_once([';', ',']).unwrap_or((c, ""));
                        let rest = rest.trim();
                        let target = rest
                            .strip_prefix("url=")
                            .or_else(|| rest.strip_prefix("URL="))
                            .or_else(|| rest.strip_prefix("Url="))
                            .unwrap_or(rest)
                            .trim_matches(['\'', '"', ' ']);
                        if let (Ok(n), Some(u)) =
                            (secs.trim().parse::<f32>(), self.base.join(target))
                        {
                            if !target.is_empty() {
                                self.doc.refresh = Some((n as u32, u));
                            }
                        }
                    }
                }
                return;
            }
            "link" | "col" | "colgroup" | "param" | "source" | "track" | "area" | "head"
            | "html" => return,
            _ => {}
        }
        let hidden = is_hidden(attrs);
        if SKIP.contains(&name) || (hidden && !VOID.contains(&name) && name != "input") {
            if !self_closing && !VOID.contains(&name) {
                self.skip = Some((name.to_string(), 1));
            }
            return;
        }
        if hidden && name != "input" {
            return;
        }

        // implicit ends
        let block = block_margin(name);
        if block.is_some() || name == "hr" || name == "table" {
            if let Some(i) = self.find_open(
                "p",
                &["table", "td", "th", "li", "blockquote", "div", "button"],
            ) {
                self.pop_to(i);
            }
        }
        match name {
            "li" => {
                if let Some(i) = self.find_open("li", &["ul", "ol", "menu", "dir", "table"]) {
                    self.pop_to(i);
                }
            }
            "dt" | "dd" => {
                for t in ["dt", "dd"] {
                    if let Some(i) = self.find_open(t, &["dl", "table"]) {
                        self.pop_to(i);
                    }
                }
            }
            "tr" => {
                if let Some(i) = self.find_open("tr", &["table"]) {
                    self.pop_to(i);
                }
            }
            "td" | "th" => {
                for t in ["td", "th"] {
                    if let Some(i) = self.find_open(t, &["tr", "table"]) {
                        self.pop_to(i);
                    }
                }
            }
            "a" => {
                if let Some(i) = self.find_open("a", &["table", "td", "div", "li"]) {
                    self.pop_to(i);
                }
            }
            "thead" | "tbody" | "tfoot" => {
                for t in ["tr", "thead", "tbody", "tfoot"] {
                    if let Some(i) = self.find_open(t, &["table"]) {
                        self.pop_to(i);
                    }
                }
            }
            _ => {}
        }

        let mut ctx = self.ctx();
        let mut margin = block.unwrap_or(0);
        let is_block = block.is_some();
        if is_block {
            self.brk(margin);
        }
        if let Some(al) = attr(attrs, "align") {
            if is_block && al.eq_ignore_ascii_case("center") {
                ctx.align = Align::Center;
            } else if is_block
                && (al.eq_ignore_ascii_case("left") || al.eq_ignore_ascii_case("right"))
            {
                ctx.align = Align::Left;
            }
        }
        let st = ctx.style;
        match name {
            "b" | "strong" | "th" | "dt" | "summary" | "legend" => ctx.style = st.with(BOLD),
            "i" | "em" | "cite" | "dfn" | "var" | "address" => ctx.style = st.with(ITALIC),
            "u" | "ins" => ctx.style = st.with(UNDERLINE),
            "s" | "strike" | "del" => ctx.style = st.with(STRIKE),
            "code" | "tt" | "kbd" | "samp" => ctx.style = st.with(MONO),
            "small" | "sub" | "sup" | "figcaption" => ctx.style = st.with_size(SIZE_SMALL),
            "big" => ctx.style = st.with_size((st.size() + 1).min(SIZE_H3)),
            "h1" => ctx.style = st.with_size(SIZE_H1).with(BOLD),
            "h2" => ctx.style = st.with_size(SIZE_H2).with(BOLD),
            "h3" => ctx.style = st.with_size(SIZE_H3).with(BOLD),
            "h4" | "h5" | "h6" => ctx.style = st.with_size(SIZE_NORMAL).with(BOLD),
            "pre" | "xmp" | "listing" | "plaintext" => {
                ctx.style = st.with(MONO);
                ctx.pre = true;
            }
            "center" | "caption" => ctx.align = Align::Center,
            // text in a table doesn't take the alignment around it
            "table" => ctx.align = Align::Left,
            "blockquote" => {
                ctx.indent += 16;
                ctx.quote = true;
            }
            "figure" | "dd" => ctx.indent += 20,
            "ul" | "ol" | "menu" | "dir" => {
                ctx.indent += 22;
                ctx.list_depth = ctx.list_depth.saturating_add(1);
                if !self.lists.is_empty() {
                    margin = 0;
                    self.space = 0;
                }
                let start = if name == "ol" {
                    Some(num_attr(attrs, "start").unwrap_or(1) as u32)
                } else {
                    None
                };
                self.lists.push(start);
            }
            "li" => {
                // an <li> outside any list (it happens) still needs room
                // for its bullet
                if ctx.list_depth == 0 {
                    ctx.indent += 22;
                }
                self.marker = match self.lists.last_mut() {
                    Some(Some(n)) => {
                        let v = num_attr(attrs, "value").map_or(*n, |v| v as u32);
                        *n = v + 1;
                        Marker::Number(v)
                    }
                    _ => Marker::Bullet(ctx.list_depth.saturating_sub(1)),
                };
            }
            "a" => {
                if let Some(u) = attr(attrs, "href").and_then(|h| self.resolve(h)) {
                    ctx.link = self.add_link(u);
                }
                if let Some(n) = attr(attrs, "name") {
                    let n = n.to_string();
                    self.add_anchor(&n);
                }
            }
            "form" => {
                let action = attr(attrs, "action")
                    .and_then(|a| self.base.join(a))
                    .unwrap_or_else(|| self.base.clone());
                let post = attr(attrs, "method").is_some_and(|m| m.eq_ignore_ascii_case("post"));
                self.doc.forms.push(Form { action, post });
                ctx.form = Some(self.doc.forms.len() as u32 - 1);
            }
            "tr" => {
                self.row_cells.push(0);
                self.row_empty = true;
            }
            "td" => self.cell(),
            "q" => self.text("\""),
            _ => {}
        }
        if name == "th" {
            self.cell();
        }
        if let Some(id) = attr(attrs, "id") {
            let id = id.to_string();
            self.add_anchor(&id);
        }

        // elements with no end
        match name {
            "br" => {
                self.push_item_ctx(Inline::Break, &ctx);
                self.last_space = true;
                return;
            }
            "wbr" => return,
            "hr" => {
                self.flush();
                self.last_space = true;
                self.cell_fresh = false;
                self.space = self.space.max(6);
                self.doc.blocks.push(Block {
                    indent: ctx.indent,
                    space: self.space,
                    align: Align::Left,
                    pre: false,
                    quote: false,
                    marker: Marker::Rule,
                    items: Vec::new(),
                });
                self.space = 6;
                return;
            }
            "img" => {
                self.image(attrs, &ctx);
                return;
            }
            "input" => {
                self.input(attrs, &ctx);
                return;
            }
            "embed" | "frame" | "keygen" | "basefont" | "isindex" => return,
            "button" | "textarea" | "select" if ctx.form.is_none() => {
                // a control outside any form is for scripts, which don't run here
                if !self_closing {
                    self.skip = Some((name.to_string(), 1));
                }
                return;
            }
            "button" => {
                let t = attr(attrs, "type").unwrap_or("submit").to_ascii_lowercase();
                let kind = if t == "submit" {
                    FieldKind::Submit
                } else {
                    FieldKind::Button
                };
                let i = self.add_field(Field {
                    form: ctx.form,
                    kind,
                    name: attr(attrs, "name").unwrap_or("").to_string(),
                    value: attr(attrs, "value").unwrap_or("").to_string(),
                    label: String::new(),
                    checked: false,
                    options: Vec::new(),
                    selected: 0,
                    size: 0,
                });
                if !self_closing {
                    self.button = Some(i);
                }
                self.push_item(Inline::Field(i as u32));
                self.text_gap();
            }
            "textarea" => {
                let i = self.add_field(Field {
                    form: ctx.form,
                    kind: FieldKind::TextArea,
                    name: attr(attrs, "name").unwrap_or("").to_string(),
                    value: String::new(),
                    label: String::new(),
                    checked: false,
                    options: Vec::new(),
                    selected: 0,
                    size: num_attr(attrs, "cols").unwrap_or(30) as u32,
                });
                self.textarea = Some(i);
                self.push_item(Inline::Field(i as u32));
                self.text_gap();
            }
            "select" => {
                let i = self.add_field(Field {
                    form: ctx.form,
                    kind: FieldKind::Select,
                    name: attr(attrs, "name").unwrap_or("").to_string(),
                    value: String::new(),
                    label: String::new(),
                    checked: false,
                    options: Vec::new(),
                    selected: usize::MAX,
                    size: 0,
                });
                self.select = Some(i);
                self.push_item(Inline::Field(i as u32));
                self.text_gap();
            }
            _ => {}
        }
        if self_closing && !matches!(name, "a" | "div" | "span" | "p") {
            return;
        }
        if VOID.contains(&name) {
            return;
        }
        if self.stack.len() >= 400 {
            return; // too deep: keep the text, drop the element
        }
        self.stack.push(Open {
            tag: name.to_string(),
            ctx,
            block: is_block,
            margin,
        });
    }

    /// A table cell starts: a gap after the row's earlier cells.
    fn cell(&mut self) {
        let n = self.row_cells.last().copied();
        if n.is_some_and(|n| n > 0) && !self.row_empty {
            // the next cell goes on along the row
            self.pending_break = false;
            self.push_item(Inline::Gap);
            self.last_space = true;
        }
        self.cell_fresh = true;
        if let Some(c) = self.row_cells.last_mut() {
            *c += 1;
        }
    }

    fn text_gap(&mut self) {
        self.last_space = false;
    }

    fn add_field(&mut self, f: Field) -> usize {
        self.doc.fields.push(f);
        self.doc.fields.len() - 1
    }

    fn end_option(&mut self) {
        if let (Some(sel), Some((label, value, selected))) = (self.select, self.option.take()) {
            let mut l = String::new();
            for c in label
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
            {
                push_latin1(&mut l, c);
            }
            let v = if value == "\u{0}" {
                label.trim().to_string()
            } else {
                value
            };
            let f = &mut self.doc.fields[sel];
            if selected || f.selected == usize::MAX {
                f.selected = f.options.len();
            }
            f.options.push((l, v));
        }
    }

    fn end(&mut self, name: &str) {
        if let Some((tag, depth)) = self.skip.as_mut() {
            if tag == name {
                *depth -= 1;
                if *depth == 0 {
                    self.skip = None;
                }
            }
            return;
        }
        match name {
            "title" => {
                self.in_title = false;
                return;
            }
            "textarea" => {
                self.textarea = None;
                return;
            }
            "option" | "optgroup" => {
                self.end_option();
                return;
            }
            "select" => {
                self.end_option();
                if let Some(i) = self.select.take() {
                    let f = &mut self.doc.fields[i];
                    if f.selected == usize::MAX {
                        f.selected = 0;
                    }
                }
                return;
            }
            "button" => {
                self.button = None;
            }
            _ => {}
        }
        if self.select.is_some() {
            return;
        }
        if name == "br" {
            // </br> is read as <br>
            self.start("br", &[], true);
            return;
        }
        if name == "p"
            && self
                .find_open("p", &["table", "td", "th", "li", "blockquote", "div"])
                .is_none()
        {
            // </p> with no <p>: an empty paragraph
            self.brk(8);
            return;
        }
        let stop: &[&str] = match name {
            "li" => &["ul", "ol", "table"],
            "td" | "th" => &["tr", "table"],
            "tr" => &["table"],
            "a" | "b" | "i" | "em" | "strong" | "span" | "font" | "u" | "small" | "big"
            | "code" => &["td", "th", "table", "li"],
            _ => &[],
        };
        if let Some(i) = self.find_open(name, stop) {
            self.pop_to(i);
        }
    }

    fn image(&mut self, attrs: &[(String, String)], ctx: &Ctx) {
        let mut src = attr(attrs, "src").unwrap_or("").to_string();
        // lazy loaders keep the real one aside
        for k in ["data-src", "data-lazy-src", "data-original"] {
            if let Some(v) = attr(attrs, k) {
                if src.is_empty() || src.starts_with("data:") {
                    src = v.to_string();
                }
            }
        }
        let attr_w = num_attr(attrs, "width");
        let attr_h = num_attr(attrs, "height");
        // the smallest srcset candidate that is still big enough
        if let Some(set) = attr(attrs, "srcset").or_else(|| attr(attrs, "data-srcset")) {
            if let Some(pick) = pick_srcset(set, attr_w.unwrap_or(0)) {
                src = pick;
            }
        }
        let alt: String = {
            let mut s = String::new();
            for c in attr(attrs, "alt")
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
            {
                push_latin1(&mut s, c);
            }
            s
        };
        let url = if src.is_empty() {
            None
        } else {
            self.resolve(&src)
        };
        // tracking pixels
        if attr_w.is_some_and(|w| w <= 2) && attr_h.is_some_and(|h| h <= 2) {
            return;
        }
        self.doc.images.push(Image {
            url,
            alt,
            attr_w,
            attr_h,
            state: ImgState::Pending,
        });
        let idx = self.doc.images.len() as u32 - 1;
        self.push_item_ctx(
            Inline::Image {
                idx,
                link: ctx.link,
            },
            ctx,
        );
        self.last_space = false;
    }

    fn input(&mut self, attrs: &[(String, String)], ctx: &Ctx) {
        let t = attr(attrs, "type").unwrap_or("text").to_ascii_lowercase();
        let kind = match t.as_str() {
            "hidden" => FieldKind::Hidden,
            "password" => FieldKind::Password,
            "submit" | "image" => FieldKind::Submit,
            "button" | "reset" => FieldKind::Button,
            "checkbox" => FieldKind::Checkbox,
            "radio" => FieldKind::Radio,
            "file" | "color" | "range" => return,
            _ => FieldKind::Text,
        };
        if ctx.form.is_none() {
            return; // for scripts
        }
        let value = attr(attrs, "value").unwrap_or("").to_string();
        let label = match kind {
            FieldKind::Submit => {
                let v = attr(attrs, "value")
                    .or_else(|| attr(attrs, "alt"))
                    .unwrap_or("Submit");
                let mut s = String::new();
                v.chars().for_each(|c| push_latin1(&mut s, c));
                s
            }
            FieldKind::Button => value.clone(),
            _ => attr(attrs, "placeholder")
                .map(|p| {
                    let mut s = String::new();
                    p.chars().for_each(|c| push_latin1(&mut s, c));
                    s
                })
                .unwrap_or_default(),
        };
        let i = self.add_field(Field {
            form: ctx.form,
            kind,
            name: attr(attrs, "name").unwrap_or("").to_string(),
            value,
            label,
            checked: attr(attrs, "checked").is_some(),
            options: Vec::new(),
            selected: 0,
            size: num_attr(attrs, "size").unwrap_or(20) as u32,
        });
        if kind != FieldKind::Hidden && !is_hidden(attrs) {
            self.push_item_ctx(Inline::Field(i as u32), ctx);
            self.last_space = false;
        }
    }
}

/// From "a.jpg 320w, b.jpg 640w" (or 1x/2x): the smallest at least `want`
/// pixels wide (or the smallest of all), so images cost as little as they can.
fn pick_srcset(set: &str, want: i32) -> Option<String> {
    let mut cands: Vec<(f32, String)> = Vec::new();
    for c in set.split(", ").flat_map(|p| p.split(",\n")) {
        let mut parts = c.split_whitespace();
        let Some(u) = parts.next() else { continue };
        let d = parts.next().unwrap_or("1x");
        let v = if let Some(w) = d.strip_suffix('w') {
            w.parse::<f32>().unwrap_or(0.0)
        } else if let Some(x) = d.strip_suffix('x') {
            x.parse::<f32>().unwrap_or(1.0) * want.max(1) as f32
        } else {
            0.0
        };
        cands.push((v, u.trim_end_matches(',').to_string()));
    }
    cands.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let want = want.max(1) as f32;
    cands
        .iter()
        .find(|(v, _)| *v >= want)
        .or(cands.first())
        .map(|(_, u)| u.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(d: &Doc) -> Vec<String> {
        d.blocks
            .iter()
            .map(|b| {
                b.items
                    .iter()
                    .filter_map(|i| match i {
                        Inline::Text { text, .. } => Some(text.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect()
    }

    #[test]
    fn basic() {
        let u = Url::parse("http://x.org/a/").unwrap();
        let d = parse(
            "<html><head><title>T &amp; t</title><style>p{}</style><script>if(a<b)x()</script></head>\
             <body><h1>Hi</h1><p>one   <b>two</b>\n three<p>four &mdash; &#8220;q&#8221; caf&eacute;\
             <ul><li>a<li>b</ul><a href=\"../x\">link</a><div hidden>no</div><div style=\"display: none\">no</div></body>",
            &u,
        );
        assert_eq!(d.title, "T & t");
        let t = texts(&d);
        assert_eq!(t[0], "Hi");
        assert_eq!(t[1], "one |two| three");
        assert_eq!(t[2], "four -- \"q\" caf\u{e9}");
        assert_eq!(t[3], "a");
        assert_eq!(t[4], "b");
        assert_eq!(t[5], "link");
        assert_eq!(t.len(), 6);
        assert_eq!(d.links[0].to_string(), "http://x.org/x");
        assert!(matches!(d.blocks[3].marker, Marker::Bullet(0)));
    }

    #[test]
    fn stray_li() {
        let u = Url::parse("http://x.org/").unwrap();
        let d = parse("<nav><li>a<li>b</nav><ul><li>c</ul>", &u);
        assert_eq!(texts(&d), ["a", "b", "c"]);
        // the same room for the bullet as in a list
        for b in &d.blocks {
            assert_eq!(b.indent, 22);
            assert!(matches!(b.marker, Marker::Bullet(0)));
        }
    }

    #[test]
    fn forms() {
        let u = Url::parse("http://x.org/").unwrap();
        let d = parse(
            "<form action=/s method=get><input name=q value='a b'><select name=c><option>x<option selected value=2>y</select>\
             <input type=hidden name=h value=1><input type=submit value=Go></form>",
            &u,
        );
        assert_eq!(d.fields.len(), 4);
        assert_eq!(d.fields[1].selected, 1);
        let data = d.form_data(0, Some(3));
        assert_eq!(
            data,
            vec![
                ("q".into(), "a b".into()),
                ("c".into(), "2".into()),
                ("h".into(), "1".into()),
                ("".to_string(), "".to_string())
            ][..3]
                .to_vec()
        );
    }

    #[test]
    fn srcset() {
        assert_eq!(
            pick_srcset("a.jpg 320w, b.jpg 640w, c.jpg 1280w", 400).unwrap(),
            "b.jpg"
        );
        assert_eq!(pick_srcset("a.jpg 1x, b.jpg 2x", 100).unwrap(), "a.jpg");
    }
}
