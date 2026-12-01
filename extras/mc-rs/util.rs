//! util.rs - small helpers: UTF-8 decoding, number and date formatting,
//! paths. Strings are byte strings, as in the C version.

use crate::sys;

/// Decode one UTF-8 character at s[*i] and advance *i past it. Malformed
/// input decodes to '?' so it can always be displayed.
pub fn utf8_next(s: &[u8], i: &mut usize) -> u32 {
    let mut c = s[*i] as u32;
    *i += 1;
    let mut extra;
    if c < 0x80 {
        extra = 0;
    } else if c & 0xE0 == 0xC0 {
        c &= 0x1F;
        extra = 1;
    } else if c & 0xF0 == 0xE0 {
        c &= 0x0F;
        extra = 2;
    } else if c & 0xF8 == 0xF0 {
        c &= 0x07;
        extra = 3;
    } else {
        return '?' as u32;
    }
    while extra > 0 {
        if *i >= s.len() || s[*i] & 0xC0 != 0x80 {
            return '?' as u32;
        }
        c = (c << 6) | (s[*i] & 0x3F) as u32;
        *i += 1;
        extra -= 1;
    }
    c
}

/// The characters of a UTF-8 byte string.
pub fn utf8_decode(s: &[u8]) -> Vec<u32> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        out.push(utf8_next(s, &mut i));
    }
    out
}

/// Number of characters (screen columns) in a UTF-8 string.
pub fn utf8_len(s: &[u8]) -> i32 {
    s.iter().filter(|&&b| b & 0xC0 != 0x80).count() as i32
}

/// Append the UTF-8 encoding of c.
pub fn utf8_push(out: &mut Vec<u8>, c: u32) {
    if c < 0x80 {
        out.push(c as u8);
    } else if c < 0x800 {
        out.push((0xC0 | (c >> 6)) as u8);
        out.push((0x80 | (c & 0x3F)) as u8);
    } else if c < 0x10000 {
        out.push((0xE0 | (c >> 12)) as u8);
        out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
        out.push((0x80 | (c & 0x3F)) as u8);
    } else {
        out.push((0xF0 | (c >> 18)) as u8);
        out.push((0x80 | ((c >> 12) & 0x3F)) as u8);
        out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
        out.push((0x80 | (c & 0x3F)) as u8);
    }
}

/// Concatenate byte strings.
pub fn cat(parts: &[&[u8]]) -> Vec<u8> {
    let mut v = Vec::new();
    for p in parts {
        v.extend_from_slice(p);
    }
    v
}

/// Size right-aligned in exactly `width` columns, switching to K/M/G units
/// when the plain number does not fit (the panel "Size" column).
pub fn fmt_size(width: usize, size: i64) -> Vec<u8> {
    let units = b"KMGTP";
    let mut size = if size < 0 { 0 } else { size };
    let mut out = format!("{:>w$}", size, w = width);
    let mut u = 0;
    while out.len() > width && u < 5 {
        size = (size + 1023) / 1024;
        out = format!("{:>w$}{}", size, units[u] as char, w = width - 1);
        u += 1;
    }
    out.into_bytes()
}

/// Size in at most 4 digits plus a unit: "2077M", "926G" (free space).
pub fn fmt_short(bytes: i64) -> String {
    let units = ["", "K", "M", "G", "T", "P"];
    let mut bytes = bytes;
    let mut u = 0;
    while bytes >= 10000 && u < 5 {
        bytes /= 1024;
        u += 1;
    }
    format!("{}{}", bytes, units[u])
}

/// 1234567 -> "1,234,567".
pub fn fmt_commas(v: i64) -> String {
    let digits = format!("{}", v);
    let b = digits.as_bytes();
    let mut out = String::new();
    for (i, &c) in b.iter().enumerate() {
        if i > 0 && (b.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c as char);
    }
    out
}

/// mc's 12-column date: "Nov 16 22:55", or "Nov 16  2025" if old.
pub fn fmt_time(t: i64) -> Vec<u8> {
    let months = b"JanFebMarAprMayJunJulAugSepOctNovDec";
    let now = sys::now();
    let tm = match sys::localtime(t) {
        Some(tm) => tm,
        None => return b"            ".to_vec(),
    };
    let m = tm[4] as usize * 3;
    let mon = std::str::from_utf8(&months[m..m + 3]).unwrap_or("???");
    // Like ls -l: show the time for the last six months, else the year.
    let s = if now - t > 6 * 30 * 24 * 3600 || t - now > 3600 {
        format!("{} {:>2}  {:>4}", mon, tm[3], tm[5] + 1900)
    } else {
        format!("{} {:>2} {:02}:{:02}", mon, tm[3], tm[2], tm[1])
    };
    s.into_bytes()
}

/// dir + "/" + name.
pub fn path_join(dir: &[u8], name: &[u8]) -> Vec<u8> {
    let mut out = dir.to_vec();
    if !dir.is_empty() && dir[dir.len() - 1] != b'/' {
        out.push(b'/');
    }
    out.extend_from_slice(name);
    out
}

/// Collapse "//", "." and ".." in an absolute path.
pub fn path_normalize(path: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    // rsc gap G224: no <[u8]>::split, so split_bytes().
    for comp in split_bytes(path, b'/') {
        if comp.is_empty() || comp == b"." {
            continue;
        }
        if comp == b".." {
            while !out.is_empty() && out[out.len() - 1] != b'/' {
                out.pop();
            }
            out.pop(); // drop the slash too
            continue;
        }
        out.push(b'/');
        out.extend_from_slice(comp);
    }
    if out.is_empty() {
        out.push(b'/');
    }
    out
}

/// Is `path` `dir` itself or somewhere below it?
pub fn path_inside(path: &[u8], dir: &[u8]) -> bool {
    if dir == b"/" {
        return true;
    }
    path.starts_with(dir) && (path.len() == dir.len() || path[dir.len()] == b'/')
}

/// The last component of a path.
pub fn path_base(path: &[u8]) -> &[u8] {
    match path.iter().rposition(|&c| c == b'/') {
        Some(i) if i + 1 < path.len() => &path[i + 1..],
        _ => path,
    }
}

/// The pieces of `s` between the bytes `sep`, like `s.split(|&c| c == sep)`.
pub fn split_bytes(s: &[u8], sep: u8) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 0..s.len() {
        if s[i] == sep {
            out.push(&s[start..i]);
            start = i + 1;
        }
    }
    out.push(&s[start..]);
    out
}

/// Byte-string search: the index of `needle` in `hay`.
pub fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > hay.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// Parse an integer like strtol(s, NULL, 0): decimal, 0x hex or 0 octal,
/// with an optional sign; stops at the first bad character.
pub fn strtol(s: &[u8]) -> i64 {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || s[i] == b'\t') {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut base = 10;
    if i + 1 < s.len() && s[i] == b'0' && (s[i + 1] == b'x' || s[i + 1] == b'X') {
        base = 16;
        i += 2;
    } else if i < s.len() && s[i] == b'0' {
        base = 8;
    }
    let mut v: i64 = 0;
    while i < s.len() {
        let d = match s[i] {
            b'0'..=b'9' => (s[i] - b'0') as i64,
            b'a'..=b'f' => (s[i] - b'a' + 10) as i64,
            b'A'..=b'F' => (s[i] - b'A' + 10) as i64,
            _ => break,
        };
        if d >= base {
            break;
        }
        v = v.saturating_mul(base).saturating_add(d);
        i += 1;
    }
    if neg {
        -v
    } else {
        v
    }
}
