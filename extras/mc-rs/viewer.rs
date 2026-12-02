//! viewer.rs - the F3 viewer: text, hex, search, Markdown rendering.
//!
//! The file is mmap()ed, so opening is instant and only the pages that
//! are looked at are read from the SD card. Line starts are indexed
//! lazily, as far as the display needs them; only End and searching
//! backwards from it walk the whole file.
//!
//! Drawing works line by line: render_line() turns one line of the file
//! into a row of cells (character, colour, and the file offset it came
//! from, for search highlighting), possibly with forced breaks in it (a
//! Markdown table's first row also draws the table's top border).
//! layout() then cuts the cells into screen rows: at each forced break,
//! and with wrapping on also every `width` cells. The scroll position is a
//! line number plus a row within that line.

use crate::keys::*;
use crate::menu::{keybar_draw, keybar_hit};
use crate::os;
use crate::screen::*;
use crate::skin::*;
use crate::sys;
use crate::util::*;

const MAX_CELLS: usize = 8192; // longest rendered line; the rest is cut
const MAX_BREAKS: usize = 8; // forced row breaks within one line
const MAX_ROWS: usize = MAX_CELLS + MAX_BREAKS + 1;
const MAX_COLS: usize = 32; // table columns
const MAX_TABLE: i64 = 500; // table rows looked at around a line

// Per-line flags from the Markdown pre-scan (fenced code blocks span
// lines, so they can't be found by looking at one line alone).
const L_FENCE: u8 = 1; // a ``` or ~~~ line
const L_CODE: u8 = 2; // inside a fenced block

#[derive(Clone, Copy)]
struct VCell {
    ch: u32,
    attr: u16,
    src: i64, // file offset of the character, -1 if none
}

/// The layout of the Markdown table around the line being drawn, kept
/// because every row of a table needs the widths of all of them.
struct Table {
    first: i64, // its lines (first < 0: none cached)
    last: i64,
    cols: usize,
    width: [i32; MAX_COLS], // widest rendered cell of each column
    align: [u8; MAX_COLS],  // 'l', 'c' or 'r' from the delimiter row
}

struct View {
    path: Vec<u8>,
    ptr: *const u8,
    size: i64,

    line: Vec<i64>,  // start offset of each indexed line
    lflags: Vec<u8>, // L_* per line
    complete: bool,  // every line is indexed
    in_fence: bool,  // pre-scan state

    wrap: bool,
    hex: bool,
    md: bool,
    top: i64, // text mode: first line
    sub: i64, // row within it
    hex_top: i64, // hex mode: offset of the first row
    hscroll: i32, // unwrapped text: first column shown
    shown_end: i64, // offset just past the last byte on screen

    found: i64, // last search match, < 0 if none
    found_len: i64,
    search: Vec<u8>,

    cells: Vec<VCell>,
    brk: Vec<usize>,          // forced breaks: cell indices
    rows: Vec<(usize, usize)>, // layout() result: cells [start, end)
    tbl: Table,
    cols: i32, // the screen width the cells are laid out for
}

fn is_fence(p: &[u8]) -> bool {
    let mut i = 0;
    while i < 3 && i < p.len() && p[i] == b' ' {
        i += 1;
    }
    let p = &p[i..];
    p.len() >= 3 && (&p[..3] == b"```" || &p[..3] == b"~~~")
}

fn memchr(d: &[u8], c: u8) -> Option<usize> {
    d.iter().position(|&b| b == c)
}

impl View {
    /// The file's bytes. The mapping lives as long as the View, which only
    /// view_file() holds, so the lifetime is not tied to `self`: that lets
    /// the renderer read the data while it fills in `self.cells`.
    fn data(&self) -> &'static [u8] {
        if self.size == 0 {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.ptr, self.size as usize) }
    }

    fn nlines(&self) -> i64 {
        self.line.len() as i64
    }

    // ---- line index -------------------------------------------------------------

    fn add_line(&mut self, start: i64) {
        let d = self.data();
        let rest = &d[start as usize..];
        let end = match memchr(rest, b'\n') {
            Some(n) => n,
            None => rest.len(),
        };
        self.line.push(start);
        if is_fence(&rest[..end]) {
            self.lflags.push(L_FENCE);
            self.in_fence = !self.in_fence;
        } else {
            self.lflags.push(if self.in_fence { L_CODE } else { 0 });
        }
    }

    /// Index lines until line `want` exists or the file ends.
    fn index_until(&mut self, want: i64) {
        let d = self.data();
        while !self.complete && self.nlines() <= want {
            let from = self.line[self.line.len() - 1];
            let nl = match memchr(&d[from as usize..], b'\n') {
                None => {
                    self.complete = true;
                    break;
                }
                Some(n) => from + n as i64,
            };
            let next = nl + 1;
            if next >= self.size {
                // a final newline ends the file
                self.complete = true;
                break;
            }
            self.add_line(next);
        }
    }

    /// Byte range of line i, without its newline (and CR).
    fn line_range(&self, i: i64) -> (i64, i64) {
        let d = self.data();
        let a = self.line[i as usize];
        let mut b = match memchr(&d[a as usize..], b'\n') {
            Some(n) => a + n as i64,
            None => self.size,
        };
        if b > a && d[(b - 1) as usize] == b'\r' {
            b -= 1;
        }
        (a, b)
    }

    /// The line containing offset `off`.
    fn line_of(&mut self, off: i64) -> i64 {
        while !self.complete && self.line[self.line.len() - 1] <= off {
            let n = self.nlines();
            self.index_until(n);
        }
        let mut lo = 0;
        let mut hi = self.nlines() - 1;
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            if self.line[mid as usize] <= off {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        lo
    }

    // ---- rendering a line into cells ---------------------------------------------

    fn put(&mut self, ch: u32, attr: i32, src: i64) {
        if self.cells.len() < MAX_CELLS {
            self.cells.push(VCell { ch, attr: attr as u16, src });
        }
    }

    fn put_str(&mut self, s: &str, attr: i32) {
        for c in s.chars() {
            self.put(c as u32, attr, -1);
        }
    }

    /// Start a new screen row here, whatever the wrapping.
    fn put_break(&mut self) {
        if self.brk.len() < MAX_BREAKS {
            let n = self.cells.len();
            self.brk.push(n);
        }
    }

    /// Decode one character at offset i (bounded by b); returns it and its
    /// length. Bytes that are not valid UTF-8 show as '.', control
    /// characters too.
    fn decode(&self, i: i64, b: i64) -> (u32, i64) {
        let d = self.data();
        let p = i as usize;
        let mut c = d[p] as u32;
        if c < 0x80 {
            let shown = if c < 0x20 || c == 0x7F {
                if c == '\t' as u32 {
                    c
                } else {
                    '.' as u32
                }
            } else {
                c
            };
            return (shown, 1);
        }
        let n: i64 = if c & 0xE0 == 0xC0 {
            1
        } else if c & 0xF0 == 0xE0 {
            2
        } else if c & 0xF8 == 0xF0 {
            3
        } else {
            -1
        };
        if n < 0 || i + n >= b {
            return ('.' as u32, 1);
        }
        c &= 0x3F >> n;
        for k in 1..=n as usize {
            if d[p + k] & 0xC0 != 0x80 {
                return ('.' as u32, 1);
            }
            c = (c << 6) | (d[p + k] & 0x3F) as u32;
        }
        (c, n + 1)
    }

    /// One character from the file (tabs expand to the next multiple of
    /// 8); returns its length in bytes.
    fn put_char(&mut self, i: i64, b: i64, attr: i32) -> i64 {
        let (c, len) = self.decode(i, b);
        if c == '\t' as u32 {
            loop {
                self.put(' ' as u32, attr, i);
                if self.cells.len() % 8 == 0 || self.cells.len() >= MAX_CELLS {
                    break;
                }
            }
        } else {
            self.put(c, attr, i);
        }
        len
    }

    fn put_raw(&mut self, a: i64, b: i64, attr: i32) {
        let mut a = a;
        while a < b {
            a += self.put_char(a, b, attr);
        }
    }

    /// Find the closing `c` (a single char) for emphasis starting at i.
    fn find_close(&self, i: i64, b: i64, c: u8, twice: bool) -> i64 {
        let d = self.data();
        let mut i = i + 1;
        while i < b {
            let u = i as usize;
            if d[u] == b'\\' {
                i += 2;
                continue;
            }
            if d[u] == c && !d[u - 1].is_ascii_whitespace() && (!twice || (i + 1 < b && d[u + 1] == c)) {
                return i;
            }
            i += 1;
        }
        -1
    }

    /// Inline Markdown: `code`, **bold**, *italic*, [links](url), ![images],
    /// <autolinks> and backslash escapes, in base colour `base`.
    fn put_inline(&mut self, a: i64, b: i64, base: i32) {
        let d = self.data();
        let at = |i: i64| d[i as usize];
        let mut bold = false;
        let mut ital = false;
        let mut i = a;
        while i < b {
            let c = at(i);
            let attr = if bold && base == A_VIEW {
                A_MD_BOLD
            } else if ital && base == A_VIEW {
                A_MD_ITALIC
            } else {
                base
            };
            if c == b'\\' && i + 1 < b && at(i + 1).is_ascii_punctuation() {
                i += 1 + self.put_char(i + 1, b, attr);
                continue;
            }
            if c == b'`' {
                // code span: `x` or ``x``
                let mut n = 0;
                while i + n < b && at(i + n) == b'`' {
                    n += 1;
                }
                let mut j = i + n;
                while j + n <= b {
                    let mut k = 0;
                    while k < n && at(j + k) == b'`' {
                        k += 1;
                    }
                    if k == n && (j + n == b || at(j + n) != b'`') {
                        break;
                    }
                    j += 1;
                }
                if j + n <= b {
                    self.put_raw(i + n, j, A_MD_CODE);
                    i = j + n;
                    continue;
                }
            }
            if (c == b'*' || c == b'_') && i + 1 < b && at(i + 1) == c {
                if bold || self.find_close(i + 1, b, c, true) > 0 {
                    bold = !bold;
                    i += 2;
                    continue;
                }
            }
            if c == b'*' || c == b'_' {
                let word_inside =
                    c == b'_' && i > a && at(i - 1).is_ascii_alphanumeric() && i + 1 < b && at(i + 1).is_ascii_alphanumeric();
                if !word_inside {
                    if ital && i > a && !at(i - 1).is_ascii_whitespace() {
                        ital = false;
                        i += 1;
                        continue;
                    }
                    if !ital && i + 1 < b && !at(i + 1).is_ascii_whitespace() && self.find_close(i, b, c, false) > 0 {
                        ital = true;
                        i += 1;
                        continue;
                    }
                }
            }
            if c == b'[' || (c == b'!' && i + 1 < b && at(i + 1) == b'[') {
                let t0 = i + if c == b'!' { 2 } else { 1 };
                let mut t1 = t0;
                while t1 < b && at(t1) != b']' {
                    t1 += 1;
                }
                if t1 + 1 < b && at(t1 + 1) == b'(' {
                    let u0 = t1 + 2;
                    let mut u1 = u0;
                    while u1 < b && at(u1) != b')' {
                        u1 += 1;
                    }
                    if u1 < b {
                        if c == b'!' {
                            self.put_str("[image: ", A_MD_RULE);
                            self.put_raw(t0, t1, A_MD_RULE);
                            self.put_str("]", A_MD_RULE);
                        } else {
                            self.put_raw(t0, t1, A_MD_LINK);
                            if at(u0) != b'#' {
                                // skip in-page anchors
                                self.put_str(" <", A_MD_RULE);
                                self.put_raw(u0, u1, A_MD_RULE);
                                self.put_str(">", A_MD_RULE);
                            }
                        }
                        i = u1 + 1;
                        continue;
                    }
                }
            }
            if c == b'<' && b - i > 8 {
                let s = &d[(i + 1) as usize..];
                if s.starts_with(b"http") || s.starts_with(b"mailto") {
                    let mut j = i + 1;
                    while j < b && at(j) != b'>' && at(j) != b' ' {
                        j += 1;
                    }
                    if j < b && at(j) == b'>' {
                        self.put_raw(i + 1, j, A_MD_LINK);
                        i = j + 1;
                        continue;
                    }
                }
            }
            i += self.put_char(i, b, attr);
        }
    }

    fn is_blank(&self, a: i64, b: i64) -> bool {
        let d = self.data();
        let mut a = a;
        while a < b && (d[a as usize] == b' ' || d[a as usize] == b'\t') {
            a += 1;
        }
        a == b
    }

    /// A table delimiter row: only | - : and spaces, with at least one '-'.
    fn is_table_rule(&self, a: i64, b: i64) -> bool {
        let d = self.data();
        let mut dash = false;
        for &c in d[a as usize..b as usize].iter() {
            if c == b'-' {
                dash = true;
            } else if c != b'|' && c != b':' && c != b' ' {
                return false;
            }
        }
        dash
    }

    /// Number of leading spaces (a tab counts as 4), and where the text starts.
    fn indent_of(&self, a: i64, b: i64) -> (i32, i64) {
        let d = self.data();
        let mut n = 0;
        let mut a = a;
        while a < b && (d[a as usize] == b' ' || d[a as usize] == b'\t') {
            n += if d[a as usize] == b'\t' { 4 } else { 1 };
            a += 1;
        }
        (n, a)
    }

    // ---- Markdown tables -----------------------------------------------------------

    /// Could line ln be part of a table: plain text containing a '|'?
    fn has_pipe(&self, ln: i64) -> bool {
        if self.lflags[ln as usize] & (L_CODE | L_FENCE) != 0 {
            return false;
        }
        let (a, b) = self.line_range(ln);
        !self.is_blank(a, b) && self.data()[a as usize..b as usize].contains(&b'|')
    }

    /// Split a table row into trimmed cells [start, end). Outer pipes are
    /// optional; "\|" and pipes inside `code` don't split.
    fn split_row(&self, a: i64, b: i64) -> Vec<(i64, i64)> {
        let d = self.data();
        let at = |i: i64| d[i as usize];
        let mut a = a;
        let mut b = b;
        while a < b && (at(a) == b' ' || at(a) == b'\t') {
            a += 1;
        }
        while b > a && (at(b - 1) == b' ' || at(b - 1) == b'\t') {
            b -= 1;
        }
        if a < b && at(a) == b'|' {
            a += 1;
        }
        if b > a && at(b - 1) == b'|' && !(b - 2 >= a && at(b - 2) == b'\\') {
            b -= 1;
        }
        let mut cells = Vec::new();
        let mut code = false;
        let mut start = a;
        let mut p = a;
        while p <= b {
            if p < b && at(p) == b'`' {
                code = !code;
            }
            if p == b || (at(p) == b'|' && !code && (p == a || at(p - 1) != b'\\')) {
                let mut s0 = start;
                let mut e0 = p;
                while s0 < e0 && at(s0) == b' ' {
                    s0 += 1;
                }
                while e0 > s0 && at(e0 - 1) == b' ' {
                    e0 -= 1;
                }
                if cells.len() < MAX_COLS {
                    cells.push((s0, e0));
                }
                start = p + 1;
            }
            p += 1;
        }
        cells
    }

    /// Width of [a, b) once rendered (Markdown markup takes no room).
    fn inline_width(&mut self, a: i64, b: i64) -> i32 {
        let save = self.cells.len();
        self.put_inline(a, b, A_VIEW);
        let w = (self.cells.len() - save) as i32;
        self.cells.truncate(save);
        w
    }

    /// Is line ln in a table (a header row, then a delimiter row like
    /// "|---|:--:|", then body rows)? Measures it into self.tbl if so.
    fn table_at(&mut self, ln: i64) -> bool {
        if self.tbl.first >= 0 && ln >= self.tbl.first && ln <= self.tbl.last {
            return true;
        }
        if !self.has_pipe(ln) {
            return false;
        }
        let mut first = ln;
        let mut last = ln;
        while first > 0 && ln - first < MAX_TABLE && self.has_pipe(first - 1) {
            first -= 1;
        }
        loop {
            self.index_until(last + 1);
            if last + 1 >= self.nlines() || last - ln >= MAX_TABLE || !self.has_pipe(last + 1) {
                break;
            }
            last += 1;
        }
        if last == first {
            return false;
        }
        let (a, b) = self.line_range(first + 1);
        if !self.is_table_rule(a, b) {
            return false;
        }
        let d = self.data();
        self.tbl.first = first;
        self.tbl.last = last;
        let rule = self.split_row(a, b);
        self.tbl.cols = rule.len();
        for (c, &(ca, cb)) in rule.iter().enumerate() {
            let left = ca < cb && d[ca as usize] == b':';
            let right = ca < cb && d[(cb - 1) as usize] == b':';
            self.tbl.align[c] = if left && right {
                b'c'
            } else if right {
                b'r'
            } else {
                b'l'
            };
            self.tbl.width[c] = 3;
        }
        for i in first..=last {
            if i == first + 1 {
                continue;
            }
            let (a, b) = self.line_range(i);
            let cells = self.split_row(a, b);
            for (c, &(ca, cb)) in cells.iter().enumerate() {
                if c >= self.tbl.cols {
                    break;
                }
                let w = self.inline_width(ca, cb);
                if w > self.tbl.width[c] {
                    self.tbl.width[c] = w;
                }
            }
        }
        true
    }

    /// A border line: left, the column runs joined by mid, then right.
    fn put_border(&mut self, left: u32, mid: u32, right: u32) {
        self.put(left, A_MD_RULE, -1);
        for c in 0..self.tbl.cols {
            for _ in 0..self.tbl.width[c] + 2 {
                self.put(BOX_H, A_MD_RULE, -1);
            }
            self.put(if c == self.tbl.cols - 1 { right } else { mid }, A_MD_RULE, -1);
        }
    }

    fn render_table_row(&mut self, ln: i64, a: i64, b: i64) {
        if ln == self.tbl.first {
            self.put_border(BOX_TL, 0x252C, BOX_TR); // ┌─┬─┐
            self.put_break();
        }
        if ln == self.tbl.first + 1 {
            self.put_border(BOX_LT, 0x253C, BOX_RT); // ├─┼─┤
        } else {
            let cells = self.split_row(a, b);
            self.put(BOX_V, A_MD_RULE, -1);
            for c in 0..self.tbl.cols {
                self.put(' ' as u32, A_VIEW, -1);
                let start = self.cells.len();
                if c < cells.len() {
                    let (ca, cb) = cells[c];
                    self.put_inline(ca, cb, if ln == self.tbl.first { A_MD_BOLD } else { A_VIEW });
                }
                let len = self.cells.len() - start;
                let wc = self.tbl.width[c] as usize;
                let pad = if wc > len { wc - len } else { 0 };
                let before = match self.tbl.align[c] {
                    b'r' => pad,
                    b'c' => pad / 2,
                    _ => 0,
                };
                if before > 0 && self.cells.len() + before <= MAX_CELLS {
                    let blank = VCell { ch: ' ' as u32, attr: A_VIEW as u16, src: -1 };
                    for _ in 0..before {
                        self.cells.insert(start, blank);
                    }
                }
                while self.cells.len() < start + len + pad && self.cells.len() < MAX_CELLS {
                    self.put(' ' as u32, A_VIEW, -1);
                }
                self.put(' ' as u32, A_VIEW, -1);
                self.put(BOX_V, A_MD_RULE, -1);
            }
        }
        if ln == self.tbl.last {
            self.put_break();
            self.put_border(BOX_BL, 0x2534, BOX_BR); // └─┴─┘
        }
    }

    fn render_markdown(&mut self, ln: i64, a: i64, b: i64, width: usize) {
        let d = self.data();
        let at = |i: i64| d[i as usize];
        let fl = self.lflags[ln as usize];
        if fl & L_FENCE != 0 {
            self.put_raw(a, b, A_MD_RULE);
            return;
        }
        if fl & L_CODE != 0 {
            self.put_raw(a, b, A_MD_CODE);
            return;
        }
        let (ind, mut p) = self.indent_of(a, b);
        if p == b {
            return;
        }

        // "    code": indented code after a blank line (or more code)
        if ind >= 4 && ln > 0 && !(at(p) == b'-' || at(p) == b'*' || at(p) == b'+' || at(p).is_ascii_digit()) {
            let (pa, pb) = self.line_range(ln - 1);
            if self.is_blank(pa, pb) || self.indent_of(pa, pb).0 >= 4 {
                self.put_raw(a, b, A_MD_CODE);
                return;
            }
        }

        if self.table_at(ln) {
            self.render_table_row(ln, a, b);
            return;
        }

        // # Heading
        if at(p) == b'#' {
            let mut level = 0;
            while p + level < b && at(p + level) == b'#' {
                level += 1;
            }
            if level <= 6 && (p + level == b || at(p + level) == b' ') {
                let mut q = b;
                while q > p + level && (at(q - 1) == b'#' || at(q - 1) == b' ') {
                    q -= 1; // closing #'s
                }
                p += level;
                while p < q && at(p) == b' ' {
                    p += 1;
                }
                if level == 1 {
                    // a full-width band
                    self.put(' ' as u32, A_MD_H1, -1);
                }
                let attr = if level == 1 {
                    A_MD_H1
                } else if level == 2 {
                    A_MD_H2
                } else {
                    A_MD_H3
                };
                self.put_inline(p, q, attr);
                while level == 1 && self.cells.len() % width != 0 && self.cells.len() < MAX_CELLS {
                    self.put(' ' as u32, A_MD_H1, -1);
                }
                return;
            }
        }

        // --- *** ___ horizontal rule
        if at(p) == b'-' || at(p) == b'*' || at(p) == b'_' {
            let c = at(p);
            let mut count = 0;
            let mut q = p;
            while q < b && (at(q) == c || at(q) == b' ') {
                if at(q) == c {
                    count += 1;
                }
                q += 1;
            }
            if q == b && count >= 3 {
                while self.cells.len() < width && self.cells.len() < MAX_CELLS {
                    self.put(BOX_H, A_MD_RULE, a);
                }
                return;
            }
        }

        // > quote
        if at(p) == b'>' {
            while p < b && at(p) == b'>' {
                self.put_str("\u{2502} ", A_MD_RULE); // "│ "
                p += 1;
                if p < b && at(p) == b' ' {
                    p += 1;
                }
            }
            self.put_inline(p, b, A_MD_QUOTE);
            return;
        }

        // - bullet, * bullet, + bullet, 1. numbered
        if (at(p) == b'-' || at(p) == b'*' || at(p) == b'+') && p + 1 < b && at(p + 1) == b' ' {
            while (self.cells.len() as i32) < ind {
                self.put(' ' as u32, A_VIEW, -1);
            }
            self.put(0x2022, A_MD_MARK, p); // •
            self.put(' ' as u32, A_VIEW, -1);
            p += 2;
            if b - p >= 4 && at(p) == b'[' && at(p + 2) == b']' && at(p + 3) == b' ' {
                self.put_raw(p, p + 4, A_MD_MARK); // [ ] / [x]
                p += 4;
            }
            self.put_inline(p, b, A_VIEW);
            return;
        }
        let mut q = p;
        while q < b && at(q).is_ascii_digit() {
            q += 1;
        }
        if q > p && q - p < 10 && q + 1 < b && (at(q) == b'.' || at(q) == b')') && at(q + 1) == b' ' {
            while (self.cells.len() as i32) < ind {
                self.put(' ' as u32, A_VIEW, -1);
            }
            self.put_raw(p, q + 1, A_MD_MARK);
            self.put(' ' as u32, A_VIEW, -1);
            self.put_inline(q + 2, b, A_VIEW);
            return;
        }

        // a paragraph line
        while (self.cells.len() as i32) < ind {
            self.put(' ' as u32, A_VIEW, -1);
        }
        self.put_inline(p, b, A_VIEW);
    }

    /// Render line ln into self.cells; returns the number of cells.
    fn render_line(&mut self, ln: i64) -> usize {
        self.cells.clear();
        self.brk.clear();
        let (a, b) = self.line_range(ln);
        if self.md {
            let w = self.cols as usize;
            self.render_markdown(ln, a, b, w);
        } else {
            self.put_raw(a, b, A_VIEW);
        }
        self.cells.len()
    }

    /// Cut the rendered cells into screen rows (self.rows); returns the
    /// count. Every forced break starts a row; with wrapping, so does
    /// every cols-th cell of a segment.
    fn layout(&mut self) -> usize {
        let cols = self.cols as usize;
        self.rows.clear();
        let mut start = 0;
        for seg in 0..=self.brk.len() {
            let end = if seg < self.brk.len() { self.brk[seg] } else { self.cells.len() };
            let mut s = start;
            loop {
                let e = if self.wrap && end - s > cols { s + cols } else { end };
                if self.rows.len() < MAX_ROWS {
                    self.rows.push((s, e));
                }
                s = e;
                if s >= end {
                    break;
                }
            }
            start = end;
        }
        self.rows.len()
    }

    /// Screen rows that line ln takes.
    fn line_rows(&mut self, ln: i64) -> i64 {
        self.render_line(ln);
        self.layout() as i64
    }
}

// ---- scrolling --------------------------------------------------------------------

struct Geo {
    rows: i32,
    cols: i32,
}

impl Geo {
    fn body_rows(&self) -> i64 {
        if self.rows - 2 > 1 {
            (self.rows - 2) as i64
        } else {
            1
        }
    }

    fn hex_width(&self) -> i64 {
        if self.cols >= 78 {
            16
        } else {
            8
        }
    }
}

impl View {
    fn hex_max_top(&self, g: &Geo) -> i64 {
        let bpr = g.hex_width();
        let rows = (self.size + bpr - 1) / bpr;
        if rows > g.body_rows() {
            (rows - g.body_rows()) * bpr
        } else {
            0
        }
    }

    /// Is the end of the file already on screen (so Down should stop)?
    fn end_visible(&mut self, g: &Geo) -> bool {
        if self.hex {
            return self.hex_top >= self.hex_max_top(g);
        }
        let mut ln = self.top;
        let mut rows = g.body_rows() + self.sub;
        loop {
            rows -= self.line_rows(ln);
            if rows < 0 {
                return false;
            }
            self.index_until(ln + 1);
            ln += 1;
            if ln >= self.nlines() {
                return true;
            }
        }
    }

    fn scroll_down(&mut self, g: &Geo, n: i64) {
        let mut n = n;
        while n > 0 && !self.end_visible(g) {
            n -= 1;
            if self.hex {
                self.hex_top += g.hex_width();
            } else if self.sub + 1 < self.line_rows(self.top) {
                self.sub += 1;
            } else {
                self.top += 1;
                self.sub = 0;
            }
        }
    }

    fn scroll_up(&mut self, g: &Geo, n: i64) {
        for _ in 0..n {
            if self.hex {
                if self.hex_top >= g.hex_width() {
                    self.hex_top -= g.hex_width();
                }
            } else if self.sub > 0 {
                self.sub -= 1;
            } else if self.top > 0 {
                self.top -= 1;
                self.sub = self.line_rows(self.top) - 1;
            }
        }
    }

    fn go_end(&mut self, g: &Geo) {
        if self.hex {
            self.hex_top = self.hex_max_top(g);
            return;
        }
        self.index_until(0x7FFFFFFF);
        self.top = self.nlines() - 1;
        self.sub = self.line_rows(self.top) - 1;
        self.scroll_up(g, g.body_rows() - 1);
    }

    /// Put the line (or hex row) holding offset `off` at the top.
    fn go_offset(&mut self, g: &Geo, off: i64) {
        if self.hex {
            self.hex_top = off - off % g.hex_width();
            if self.hex_top > self.hex_max_top(g) {
                self.hex_top = self.hex_max_top(g);
            }
            return;
        }
        self.top = self.line_of(off);
        self.sub = 0;
        // the row of the line that shows the offset
        let n = self.render_line(self.top);
        self.layout();
        let mut i = 0;
        while i < n {
            if self.cells[i].src >= off {
                break;
            }
            i += 1;
        }
        for (r, &(s, e)) in self.rows.iter().enumerate() {
            if i >= n {
                break;
            }
            if i >= s && i < e {
                self.sub = r as i64;
                break;
            }
        }
    }

    // ---- drawing -----------------------------------------------------------------

    fn cell_attr(&self, c: &VCell) -> i32 {
        if self.found >= 0 && c.src >= self.found && c.src < self.found + self.found_len {
            return A_VIEW_FOUND;
        }
        c.attr as i32
    }

    fn draw_text(&mut self, ui: &mut Ui, g: &Geo) {
        let mut y = 1;
        let last = g.body_rows() as i32;
        let mut ln = self.top;
        let mut r = self.sub as usize;
        self.shown_end = self.size;
        while y <= last {
            self.index_until(ln);
            if ln >= self.nlines() {
                break;
            }
            let n = self.render_line(ln);
            let rows = self.layout();
            while r < rows && y <= last {
                let (start, end) = self.rows[r];
                let base = start + if self.wrap { 0 } else { self.hscroll as usize };
                let mut x = 0;
                while (x as i32) < ui.cols && base + x < end && base + x < n {
                    let c = self.cells[base + x];
                    ui.put(y, x as i32, c.ch, self.cell_attr(&c));
                    x += 1;
                }
                r += 1;
                y += 1;
            }
            let (_, b) = self.line_range(ln);
            self.shown_end = if b < self.size { b + 1 } else { b };
            ln += 1;
            r = 0;
        }
    }

    fn draw_hex(&mut self, ui: &mut Ui, g: &Geo) {
        let d = self.data();
        let bpr = g.hex_width();
        for y in 1..=g.body_rows() as i32 {
            let off = self.hex_top + (y - 1) as i64 * bpr;
            let mut x = 9;
            if off >= self.size {
                break;
            }
            ui.puts(y, 0, format!("{:08X}", off).as_bytes(), A_VIEW_DIM);
            let mut j = 0;
            while j < bpr && off + j < self.size {
                let c = d[(off + j) as usize];
                let cell = VCell { ch: 0, attr: A_VIEW as u16, src: off + j };
                let attr = self.cell_attr(&cell);
                ui.puts(y, x, format!("{:02X}", c).as_bytes(), attr);
                x += 3 + if (j + 1) % 4 == 0 { 1 } else { 0 };
                let shown = if c >= 0x20 && c < 0x7F { c as u32 } else { '.' as u32 };
                ui.put(y, (10 + bpr * 3 + bpr / 4 + j) as i32, shown, attr);
                j += 1;
            }
            self.shown_end = off + j;
        }
    }

    fn paint(&mut self, ui: &mut Ui) {
        let g = Geo { rows: ui.rows, cols: ui.cols };
        self.cols = ui.cols;
        let (rows, cols) = (ui.rows, ui.cols);
        ui.fill(0, 0, rows, cols, ' ' as u32, A_VIEW);
        if self.hex {
            self.draw_hex(ui, &g);
        } else {
            self.draw_text(ui, &g);
        }

        // status line: name, position/size, percentage
        ui.fill(0, 0, 1, cols, ' ' as u32, A_VIEW_STATUS);
        ui.text(0, 0, if cols > 40 { cols - 34 } else { cols / 2 }, &self.path, A_VIEW_STATUS, T_LEFT | T_TRIM_MID);
        if cols > 40 {
            let pct = if self.size > 0 { self.shown_end * 100 / self.size } else { 100 };
            ui.puts(0, cols - 26, format!("{}/{}", self.shown_end, self.size).as_bytes(), A_VIEW_STATUS);
            ui.puts(0, cols - 4, format!("{:>3}%", pct).as_bytes(), A_VIEW_STATUS);
        }

        let keys = [
            "Help",
            if self.wrap { "UnWrap" } else { "Wrap" },
            "Quit",
            if self.hex { "Ascii" } else { "Hex" },
            "Goto",
            "",
            "Search",
            "",
            if self.md { "Unform" } else { "Format" },
            "Quit",
        ];
        keybar_draw(ui, rows - 1, &keys);
    }

    // ---- commands ------------------------------------------------------------------

    fn do_search(&mut self, ui: &mut Ui, ask: bool) {
        let g = Geo { rows: ui.rows, cols: ui.cols };
        if ask || self.search.is_empty() {
            if !ui.dlg_input_box(b"Search", Some(b"Enter search string:"), &mut self.search, 128, 0) || self.search.is_empty() {
                return;
            }
            self.found = -1;
        }
        let d = self.data();
        let n = self.search.len() as i64;
        let start = if self.found >= 0 {
            self.found + 1
        } else if self.hex {
            self.hex_top
        } else {
            self.line[self.top as usize]
        };
        let mut i = start;
        while i + n <= self.size {
            if d[i as usize..(i + n) as usize].eq_ignore_ascii_case(&self.search) {
                break;
            }
            i += 1;
        }
        if i + n > self.size {
            ui.dlg_message(b"Search", false, b"Search string not found");
            self.found = -1;
            return;
        }
        self.found = i;
        self.found_len = n;
        self.go_offset(&g, i);
    }

    /// `buf` is the last number asked for: C keeps it in a static.
    fn go_to(&mut self, ui: &mut Ui, buf: &mut Vec<u8>) {
        let g = Geo { rows: ui.rows, cols: ui.cols };
        let prompt: &[u8] = if self.hex { b"Offset (0x for hex):" } else { b"Line number:" };
        if !ui.dlg_input_box(b"Goto", Some(prompt), buf, 32, 0) {
            return;
        }
        let n = strtol(buf);
        if self.hex {
            let off = if n < 0 {
                0
            } else if n >= self.size {
                self.size - 1
            } else {
                n
            };
            self.go_offset(&g, off);
        } else {
            self.index_until(n - 1);
            self.top = if n < 1 {
                0
            } else if n - 1 >= self.nlines() {
                self.nlines() - 1
            } else {
                n - 1
            };
            self.sub = 0;
        }
    }

    /// Toggle hex mode, keeping roughly the same place in the file.
    fn toggle_hex(&mut self, g: &Geo) {
        let off = if self.hex { self.hex_top } else { self.line[self.top as usize] };
        self.hex = !self.hex;
        self.go_offset(g, off);
    }
}

fn show_help(ui: &mut Ui) {
    ui.dlg_message(
        b"Viewer",
        false,
        b"Up/Down PgUp/PgDn Space Home/End  scroll\n\
Left/Right       sideways (unwrapped)\n\
F2 wrap   F4 hex   F5 goto   F9 markdown\n\
F7 or /  search    n  next match\n\
F3 F10 q Esc  quit",
    );
}

fn ends_with_ci(s: &[u8], suffix: &[u8]) -> bool {
    s.len() >= suffix.len() && s[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

/// View a file until the user quits. Err(errno) if it can't be opened.
/// `goto_buf` keeps the Goto box's text from one file to the next.
pub fn view_file(ui: &mut Ui, path: &[u8], goto_buf: &mut Vec<u8>) -> Result<(), i32> {
    let fd = sys::open_read(path)?;
    let st = match sys::fstat(fd) {
        Ok(st) if sys::s_isreg(st.mode) => st,
        _ => {
            let _ = sys::close(fd);
            return Err(os::EINVAL);
        }
    };
    let mut ptr: *const u8 = std::ptr::null();
    if st.size > 0 {
        let m = unsafe { os::mmap(std::ptr::null_mut(), st.size as usize, 1, 2, fd, 0) };
        if m as isize == -1 {
            let e = sys::errno();
            let _ = sys::close(fd);
            return Err(e);
        }
        ptr = m as *const u8;
    }
    let _ = sys::close(fd);

    let mut v = View {
        path: path.to_vec(),
        ptr,
        size: st.size,
        line: Vec::new(),
        lflags: Vec::new(),
        complete: false,
        in_fence: false,
        wrap: true,
        hex: false,
        md: ends_with_ci(path, b".md") || ends_with_ci(path, b".markdown"),
        top: 0,
        sub: 0,
        hex_top: 0,
        hscroll: 0,
        shown_end: 0,
        found: -1,
        found_len: 0,
        search: Vec::new(),
        cells: Vec::with_capacity(MAX_CELLS),
        brk: Vec::new(),
        rows: Vec::new(),
        tbl: Table { first: -1, last: -1, cols: 0, width: [0; MAX_COLS], align: [b'l'; MAX_COLS] },
        cols: ui.cols,
    };
    if v.size > 0 {
        v.add_line(0);
    } else {
        v.line.push(0);
        v.lflags.push(0);
        v.complete = true;
    }

    loop {
        let g = Geo { rows: ui.rows, cols: ui.cols };
        let page = if g.body_rows() - 1 > 0 { g.body_rows() - 1 } else { 1 };
        v.paint(ui);
        ui.cursor(-1, 0);
        ui.flush();
        let mut k = ui.key_get(-1);
        if k == K_MOUSE {
            let m = ui.mouse;
            if m.release {
                continue;
            }
            if m.button == 64 || m.button == 65 {
                if m.button == 64 {
                    v.scroll_up(&g, 3);
                } else {
                    v.scroll_down(&g, 3);
                }
                continue;
            }
            if m.y != ui.rows - 1 || m.button != 0 {
                continue;
            }
            k = k_f(keybar_hit(ui, m.x));
        }
        if k == K_RESIZE {
            ui.update_size();
            v.sub = 0;
        } else if k == K_QUIT || k == K_ESC || k == 'q' as i32 || k == k_f(3) || k == k_f(10) {
            break;
        } else if k == K_UP || k == 'k' as i32 {
            v.scroll_up(&g, 1);
        } else if k == K_DOWN || k == 'j' as i32 || k == K_ENTER {
            v.scroll_down(&g, 1);
        } else if k == K_PGUP || k == 'b' as i32 {
            v.scroll_up(&g, page);
        } else if k == K_PGDN || k == ' ' as i32 {
            v.scroll_down(&g, page);
        } else if k == K_HOME || k == 'g' as i32 {
            v.top = 0;
            v.sub = 0;
            v.hex_top = 0;
        } else if k == K_END || k == 'G' as i32 {
            v.go_end(&g);
        } else if k == K_LEFT {
            if !v.wrap && v.hscroll > 0 {
                v.hscroll -= if v.hscroll >= 8 { 8 } else { v.hscroll };
            }
        } else if k == K_RIGHT {
            if !v.wrap {
                v.hscroll += 8;
            }
        } else if k == k_f(1) {
            show_help(ui);
        } else if k == k_f(2) {
            v.wrap = !v.wrap;
            v.sub = 0;
            v.hscroll = 0;
        } else if k == k_f(4) {
            v.toggle_hex(&g);
        } else if k == k_f(5) {
            v.go_to(ui, goto_buf);
        } else if k == k_f(7) || k == '/' as i32 {
            v.do_search(ui, true);
        } else if k == 'n' as i32 {
            v.do_search(ui, false);
        } else if k == k_f(9) {
            v.md = !v.md;
            v.sub = 0;
        }
    }

    if v.size > 0 {
        unsafe { os::munmap(v.ptr as *mut u8, v.size as usize) };
    }
    Ok(())
}
