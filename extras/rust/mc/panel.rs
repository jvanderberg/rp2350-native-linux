//! panel.rs - one directory panel: listing, sorting, cursor, marks, drawing.
//!
//! A panel occupies a rectangle of the screen and draws itself in mc's
//! "full" listing format:
//!
//!   ┌<─ /path ─────────.[^]>┐   frame with the directory as its title
//!   │.n   Name    │ Size  │Modify time │   column headers
//!   │/..          │UP--DIR│Nov 16 22:55│   one row per entry
//!   ├──── 12 B in 1 file ───┤   separator (+ total of marked files)
//!   │ name-of-current-file  │   mini status line
//!   └──────── 9G / 14G (64%) ─┘   free space on the filesystem

use crate::screen::*;
use crate::skin::*;
use crate::sys;
use crate::util::*;

// entry.flags
pub const E_MARKED: u8 = 1; // tagged with Insert / Ctrl-T
pub const E_LINK: u8 = 2; // a symbolic link
pub const E_LINKDIR: u8 = 4; // a symbolic link to a directory
pub const E_STALE: u8 = 8; // a symbolic link to nothing
pub const E_UPDIR: u8 = 16; // the ".." entry
pub const E_EXEC: u8 = 32; // shown as executable (see load())

#[derive(Clone)]
pub struct Entry {
    pub name: Vec<u8>,
    pub size: i64,
    pub mtime: i64,
    pub mode: u32,
    pub flags: u8,
}

pub const SORT_NAME: i32 = 0;
pub const SORT_EXT: i32 = 1;
pub const SORT_SIZE: i32 = 2;
pub const SORT_MTIME: i32 = 3;

/// Listing options (Options menu), shared by both panels.
#[derive(Clone, Copy)]
pub struct Opts {
    pub show_hidden: bool, // show dot files (mc default: on)
    pub mix_files: bool,   // don't group directories first
}

pub struct Panel {
    pub path: Vec<u8>, // absolute, normalized directory
    pub e: Vec<Entry>, // entries, sorted; ".." first if present
    pub cur: i32,      // cursor index
    pub top: i32,      // first visible index
    pub sort: i32,
    pub reverse: bool,
    pub nmarked: i32,
    pub marked_bytes: i64,
    pub fs_free: i64, // free/total bytes, -1 unknown
    pub fs_total: i64,
    pub searching: bool, // quick search (Ctrl-S) active
    pub search: Vec<u8>,
    pub x: i32, // screen rectangle, set by the layout
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

// ---- file type colours ----------------------------------------------------

// Extension lists from mc's filehighlight.ini (abridged).
const EXT_ARCHIVE: &str = ";7z;ace;arc;arj;bz2;cab;cpio;deb;gz;jar;lha;lz;lz4;lzh;lzma;lzo;rar;rpm;tar;taz;tbz;tbz2;tgz;tlz;txz;tz;xz;z;zip;zoo;zst;";
const EXT_DOC: &str = ";chm;css;diz;doc;docx;dtd;htm;html;lsm;md;nfo;odp;ods;odt;pdf;php;pps;ppt;pptx;ps;rtf;sgml;sql;tex;txt;xls;xlsx;xml;";
const EXT_SOURCE: &str = ";ada;asm;awk;bash;c;cc;cgi;cpp;cxx;diff;erl;go;h;hh;hpp;hs;inc;java;js;lua;m4;mak;mjs;ml;pas;patch;pio;pl;pm;py;rb;rs;s;sh;tcl;ts;zsh;";
const EXT_MEDIA: &str = ";3gp;aac;ac3;avi;flac;flv;m4a;mid;midi;mkv;mod;mov;mp2;mp3;mp4;mpeg;mpg;ogg;ogv;opus;s3m;wav;webm;wma;wmv;xm;";
const EXT_GRAPH: &str = ";bmp;gif;ico;jpeg;jpg;pbm;pcx;pgm;png;ppm;psd;svg;tga;tif;tiff;webp;xbm;xcf;xpm;";
const EXT_DATABASE: &str = ";db;dbf;mdb;mdn;sqlite;";
const EXT_TEMP: &str = ";bak;old;swp;tmp;";

/// The extension of a name ("" if none; a leading dot doesn't count).
pub fn ext_of(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&c| c == b'.') {
        Some(i) if i > 0 => &name[i + 1..],
        _ => b"",
    }
}

/// Lower-cased extension of `name` wrapped as ";ext;" (at most 17 bytes
/// of it, as C's 20-byte key held).
fn ext_key(name: &[u8]) -> Vec<u8> {
    let mut key = vec![b';'];
    match name.iter().rposition(|&c| c == b'.') {
        Some(i) if i > 0 => {
            for &c in name[i + 1..].iter().take(17) {
                key.push(c.to_ascii_lowercase());
            }
        }
        _ => {}
    }
    key.push(b';');
    key
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.flags & (E_UPDIR | E_LINKDIR) != 0 || sys::s_isdir(self.mode)
    }

    /// The colour mc shows the entry's name in (an FG_* value).
    pub fn color(&self) -> i32 {
        if self.flags & E_UPDIR != 0 || sys::s_isdir(self.mode) || self.flags & E_LINKDIR != 0 {
            return FG_DIR;
        }
        if self.flags & E_STALE != 0 {
            return FG_STALE;
        }
        if sys::s_ischr(self.mode) || sys::s_isblk(self.mode) {
            return FG_DEVICE;
        }
        if sys::s_isfifo(self.mode) || sys::s_issock(self.mode) {
            return FG_SPECIAL;
        }
        if self.flags & E_EXEC != 0 {
            return FG_EXEC;
        }
        if self.flags & E_LINK != 0 {
            return FG_LINK;
        }
        if self.name == b"core" {
            return FG_CORE;
        }
        if self.name.last() == Some(&b'~') {
            return FG_TEMP;
        }
        let key = ext_key(&self.name);
        if key == b";;" {
            return C_LIGHTGRAY;
        }
        let lists: [(&str, i32); 7] = [
            (EXT_TEMP, FG_TEMP),
            (EXT_ARCHIVE, FG_ARCHIVE),
            (EXT_DOC, FG_DOC),
            (EXT_SOURCE, FG_SOURCE),
            (EXT_MEDIA, FG_MEDIA),
            (EXT_GRAPH, FG_GRAPH),
            (EXT_DATABASE, FG_DATABASE),
        ];
        for (list, fg) in lists.iter() {
            if find(list.as_bytes(), &key).is_some() {
                return *fg;
            }
        }
        C_LIGHTGRAY
    }

    /// The one-character type marker mc puts in front of each name.
    pub fn mark_char(&self) -> u8 {
        let m = self.mode;
        if self.flags & E_UPDIR != 0 || sys::s_isdir(m) {
            b'/'
        } else if self.flags & E_LINKDIR != 0 {
            b'~'
        } else if self.flags & E_STALE != 0 {
            b'!'
        } else if self.flags & E_LINK != 0 {
            b'@'
        } else if sys::s_isfifo(m) {
            b'|'
        } else if sys::s_issock(m) {
            b'='
        } else if sys::s_ischr(m) {
            b'-'
        } else if sys::s_isblk(m) {
            b'+'
        } else if self.flags & E_EXEC != 0 {
            b'*'
        } else {
            b' '
        }
    }
}

// ---- sorting ----------------------------------------------------------------

fn cmp_entries(a: &Entry, b: &Entry, key: i32, reverse: bool, mix: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    if a.flags & E_UPDIR != 0 {
        return Ordering::Less;
    }
    if b.flags & E_UPDIR != 0 {
        return Ordering::Greater;
    }
    if !mix && a.is_dir() != b.is_dir() {
        return if a.is_dir() { Ordering::Less } else { Ordering::Greater };
    }
    let mut r = match key {
        SORT_EXT => ext_of(&a.name).cmp(ext_of(&b.name)),
        SORT_SIZE => b.size.cmp(&a.size), // mc lists the biggest first
        SORT_MTIME => a.mtime.cmp(&b.mtime),
        _ => Ordering::Equal,
    };
    if r == Ordering::Equal {
        r = a.name.cmp(&b.name);
    }
    if reverse {
        r.reverse()
    } else {
        r
    }
}

// ---- loading ----------------------------------------------------------------

impl Panel {
    pub fn new(path: &[u8]) -> Panel {
        Panel {
            path: path_normalize(path),
            e: Vec::new(),
            cur: 0,
            top: 0,
            sort: SORT_NAME,
            reverse: false,
            nmarked: 0,
            marked_bytes: 0,
            fs_free: -1,
            fs_total: -1,
            searching: false,
            search: Vec::new(),
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        }
    }

    pub fn n(&self) -> i32 {
        self.e.len() as i32
    }

    fn sort_entries(&mut self, opts: Opts) {
        let (key, rev, mix) = (self.sort, self.reverse, opts.mix_files);
        self.e.sort_by(|a, b| cmp_entries(a, b, key, rev, mix));
    }

    /// Re-read the directory, keeping the cursor on the same name and the
    /// marks on the same files. Err(errno) if it can't be read.
    pub fn load(&mut self, opts: Opts) -> Result<(), i32> {
        let names = sys::read_dir(&self.path)?;
        let fat = sys::on_fat(&self.path);

        // Remember the cursor and the marks by name, to restore them.
        let cur_name: Option<Vec<u8>> = if (self.cur as usize) < self.e.len() {
            Some(self.e[self.cur as usize].name.clone())
        } else {
            None
        };
        let mut marks: Vec<Vec<u8>> = Vec::new();
        for e in self.e.iter() {
            if e.flags & E_MARKED != 0 {
                marks.push(e.name.clone());
            }
        }
        marks.sort();

        self.e = Vec::new();
        self.nmarked = 0;
        self.marked_bytes = 0;
        let is_root = self.path == b"/";
        for name in names {
            if name == b"." {
                continue;
            }
            if name == b".." {
                if is_root {
                    continue;
                }
            } else if name[0] == b'.' && !opts.show_hidden {
                continue;
            }
            let mut e = Entry { name, size: 0, mtime: 0, mode: 0, flags: 0 };
            if e.name == b".." {
                e.flags |= E_UPDIR;
            }
            let full = path_join(&self.path, &e.name);
            if let Ok(st) = sys::lstat(&full) {
                e.mode = st.mode;
                e.size = st.size;
                e.mtime = st.mtime;
                if sys::s_islnk(st.mode) {
                    e.flags |= E_LINK;
                    match sys::stat(&full) {
                        Err(_) => e.flags |= E_STALE,
                        Ok(t) => {
                            if sys::s_isdir(t.mode) {
                                e.flags |= E_LINKDIR;
                            }
                        }
                    }
                }
                if sys::s_isreg(st.mode) && st.mode & 0o111 != 0 && (!fat || !e.name[1..].contains(&b'.')) {
                    e.flags |= E_EXEC;
                }
            }
            if !marks.is_empty() && e.flags & E_UPDIR == 0 && marks.binary_search(&e.name).is_ok() {
                e.flags |= E_MARKED;
                self.nmarked += 1;
                self.marked_bytes += e.size;
            }
            self.e.push(e);
        }

        self.sort_entries(opts);
        match sys::fs_space(&self.path) {
            Some((free, total)) => {
                self.fs_free = free;
                self.fs_total = total;
            }
            None => {
                self.fs_free = -1;
                self.fs_total = -1;
            }
        }
        let i = match cur_name {
            Some(n) => self.find(&n),
            None => -1,
        };
        let c = if i >= 0 { i } else { self.cur };
        self.goto(c);
        Ok(())
    }

    /// Change directory; `dir` may be absolute or relative to the panel
    /// (e.g. ".."). When going up, the cursor lands on the directory we
    /// came from. Err(errno), panel unchanged, on failure.
    pub fn chdir(&mut self, dir: &[u8], opts: Opts) -> Result<(), i32> {
        let target = if dir.first() == Some(&b'/') {
            path_normalize(dir)
        } else {
            path_normalize(&path_join(&self.path, dir))
        };
        sys::access_x(&target)?;

        let old = std::mem::replace(&mut self.path, target.clone());
        // A fresh listing: drop the old entries (and their marks).
        let saved = std::mem::take(&mut self.e);
        let (saved_cur, saved_top) = (self.cur, self.top);
        self.cur = 0;
        self.top = 0;
        self.searching = false;
        if let Err(err) = self.load(opts) {
            self.path = old;
            self.e = saved;
            self.cur = saved_cur;
            self.top = saved_top;
            return Err(err);
        }

        // Going up: put the cursor on the directory we just left.
        if path_inside(&old, &target) && old != target {
            let n = target.len();
            let skip = n + if n > 1 { 1 } else { 0 };
            let rest = &old[skip..];
            let len = rest.iter().position(|&c| c == b'/').unwrap_or(rest.len());
            let idx = self.find(&rest[..len]);
            if idx >= 0 {
                self.goto(idx);
            }
        }
        Ok(())
    }

    // ---- cursor and marks -------------------------------------------------------

    /// Visible entry rows.
    pub fn list_rows(&self) -> i32 {
        if self.h - 5 > 1 {
            self.h - 5
        } else {
            1
        }
    }

    /// Put the cursor on an index.
    pub fn goto(&mut self, idx: i32) {
        let rows = self.list_rows();
        let n = self.n();
        let mut idx = idx;
        if idx >= n {
            idx = n - 1;
        }
        if idx < 0 {
            idx = 0;
        }
        self.cur = idx;
        if self.cur < self.top {
            self.top = self.cur;
        }
        if self.cur >= self.top + rows {
            self.top = self.cur - rows + 1;
        }
        if self.top > n - rows {
            self.top = n - rows;
        }
        if self.top < 0 {
            self.top = 0;
        }
    }

    pub fn move_by(&mut self, delta: i32) {
        let c = self.cur + delta;
        self.goto(c);
    }

    /// The index of `name`, or -1.
    pub fn find(&self, name: &[u8]) -> i32 {
        match self.e.iter().position(|e| e.name == name) {
            Some(i) => i as i32,
            None => -1,
        }
    }

    pub fn current(&self) -> Option<&Entry> {
        self.e.get(self.cur as usize)
    }

    /// Mouse position -> entry index, or -1.
    pub fn hit(&self, y: i32, x: i32) -> i32 {
        let row = y - (self.y + 2);
        if x <= self.x || x >= self.x + self.w - 1 {
            return -1;
        }
        if row < 0 || row >= self.list_rows() {
            return -1;
        }
        let idx = self.top + row;
        if idx < self.n() {
            idx
        } else {
            -1
        }
    }

    pub fn mark(&mut self, idx: i32, on: bool) {
        if idx < 0 || idx >= self.n() {
            return;
        }
        let e = &mut self.e[idx as usize];
        if e.flags & E_UPDIR != 0 || (e.flags & E_MARKED != 0) == on {
            return;
        }
        if on {
            e.flags |= E_MARKED;
            self.nmarked += 1;
            self.marked_bytes += e.size;
        } else {
            e.flags &= !E_MARKED;
            self.nmarked -= 1;
            self.marked_bytes -= e.size;
        }
    }

    /// Mark or unmark by a shell wildcard pattern.
    pub fn mark_glob(&mut self, pattern: &[u8], on: bool) {
        for i in 0..self.n() {
            if sys::fnmatch(pattern, &self.e[i as usize].name) {
                self.mark(i, on);
            }
        }
    }

    /// Like mc, invert only files; directories keep their state.
    pub fn invert(&mut self) {
        for i in 0..self.n() {
            let e = &self.e[i as usize];
            if !e.is_dir() {
                let on = e.flags & E_MARKED == 0;
                self.mark(i, on);
            }
        }
    }

    pub fn unmark_all(&mut self) {
        for i in 0..self.n() {
            self.mark(i, false);
        }
    }

    /// The entries an operation applies to: all marked ones, or else the
    /// one under the cursor (never "..").
    pub fn selection(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = Vec::new();
        for (i, e) in self.e.iter().enumerate() {
            if e.flags & E_MARKED != 0 {
                idx.push(i);
            }
        }
        if idx.is_empty() && !self.e.is_empty() && self.e[self.cur as usize].flags & E_UPDIR == 0 {
            idx.push(self.cur as usize);
        }
        idx
    }

    /// Quick search: move to the next entry at or after `from` whose name
    /// starts with self.search. Returns false if there is none.
    pub fn search_from(&mut self, from: i32) -> bool {
        let n = self.n();
        let s = self.search.clone();
        // exact case first, then ignoring case
        for pass in 0..2 {
            for k in 0..n {
                let i = (from + k) % n;
                let name = &self.e[i as usize].name;
                let hit = name.len() >= s.len()
                    && if pass == 0 { name[..s.len()] == s[..] } else { name[..s.len()].eq_ignore_ascii_case(&s) };
                if hit {
                    self.goto(i);
                    return true;
                }
            }
        }
        false
    }

    // ---- drawing ---------------------------------------------------------------

    /// Column layout inside the frame: x and width of name, size and date.
    /// Narrow panels drop the date, then the size.
    fn columns(&self) -> [i32; 6] {
        let inner = self.w - 2;
        let mut sw = 7;
        let mut tw = 12;
        if inner < 8 + 1 + sw + 1 + tw {
            tw = 0;
        }
        if inner < 8 + 1 + sw {
            sw = 0;
        }
        let nw = inner - if sw > 0 { sw + 1 } else { 0 } - if tw > 0 { tw + 1 } else { 0 };
        let nx = self.x + 1;
        let sx = nx + nw + 1;
        let tx = sx + sw + 1;
        [nx, nw, sx, sw, tx, tw]
    }

    fn draw_entry(&self, ui: &mut Ui, c: &[i32; 6], y: i32, idx: usize, is_cursor: bool) {
        let [nx, nw, sx, sw, tx, tw] = *c;
        let e = &self.e[idx];
        let marked = e.flags & E_MARKED != 0;
        let sep = if is_cursor { A_CURSOR } else { A_PANEL };
        let attr = if is_cursor {
            if marked {
                A_MARKED_CUR
            } else {
                A_CURSOR
            }
        } else if marked {
            A_MARKED
        } else {
            attr(e.color(), C_BLUE)
        };
        ui.put(y, nx, e.mark_char() as u32, attr);
        ui.text(y, nx + 1, nw - 1, &e.name, attr, T_LEFT | T_TRIM_MID);
        if sw > 0 {
            ui.put(y, sx - 1, BOX_V, sep);
            let buf = if e.flags & E_UPDIR != 0 { b"UP--DIR".to_vec() } else { fmt_size(sw as usize, e.size) };
            ui.text(y, sx, sw, &buf, attr, T_RIGHT);
        }
        if tw > 0 {
            ui.put(y, tx - 1, BOX_V, sep);
            ui.text(y, tx, tw, &fmt_time(e.mtime), attr, T_LEFT);
        }
    }

    /// The line between the list and the mini status.
    fn draw_separator(&self, ui: &mut Ui, y: i32) {
        ui.put(y, self.x, BOX_LT, A_PANEL);
        ui.hline(y, self.x + 1, self.w - 2, BOX_H, A_PANEL);
        ui.put(y, self.x + self.w - 1, BOX_RT, A_PANEL);
        if self.nmarked > 0 {
            let buf = format!(
                " {} B in {} file{} ",
                fmt_commas(self.marked_bytes),
                self.nmarked,
                if self.nmarked == 1 { "" } else { "s" }
            );
            let mut len = buf.len() as i32;
            if len > self.w - 2 {
                len = self.w - 2;
            }
            ui.text(y, self.x + (self.w - len) / 2, len, buf.as_bytes(), A_MARKED, T_LEFT);
        }
    }

    /// The line under the separator: what the cursor is on, or the search.
    fn draw_mini_status(&self, ui: &mut Ui, y: i32) {
        let x = self.x + 1;
        let w = self.w - 2;
        if self.searching {
            let buf = cat(&[b"/", &self.search]);
            ui.text(y, x, w, &buf, A_CURSOR, T_LEFT);
            return;
        }
        let e = match self.current() {
            Some(e) => e,
            None => return,
        };
        let buf = if e.flags & E_UPDIR != 0 {
            b"UP--DIR".to_vec()
        } else if e.flags & E_LINK != 0 {
            let tgt = sys::readlink(&path_join(&self.path, &e.name)).unwrap_or_default();
            cat(&[b"-> ", &tgt])
        } else {
            cat(&[&[e.mark_char()], &e.name])
        };
        ui.text(y, x, w, &buf, A_PANEL, T_LEFT | T_TRIM_MID);
    }

    /// Free space, right-aligned in the bottom frame line.
    fn draw_free_space(&self, ui: &mut Ui, y: i32) {
        if self.fs_total <= 0 {
            return;
        }
        let buf = format!(
            " {} / {} ({}%) ",
            fmt_short(self.fs_free),
            fmt_short(self.fs_total),
            self.fs_free * 100 / self.fs_total
        );
        let len = buf.len() as i32;
        if len <= self.w - 4 {
            ui.puts(y, self.x + self.w - 2 - len, buf.as_bytes(), A_PANEL);
        }
    }

    pub fn draw(&self, ui: &mut Ui, active: bool) {
        let sort_chars = b"nesm";
        let (x, y, w, h) = (self.x, self.y, self.w, self.h);
        let rows = self.list_rows();
        if w < 8 || h < 6 {
            return;
        }
        let c = self.columns();
        let [nx, nw, sx, sw, tx, tw] = c;
        ui.fill(y, x, h, w, ' ' as u32, A_PANEL);
        ui.draw_box(y, x, h, w, A_PANEL);

        // Title: "┌<─ /the/path ─────.[^]>┐"; the path is highlighted in
        // the active panel and shortened from the left when too long.
        ui.put(y, x + 1, '<' as u32, A_PANEL);
        ui.puts(y, x + w - 6, b".[^]>", A_PANEL);
        let mut tw2 = utf8_len(&self.path);
        if tw2 > w - 12 {
            tw2 = w - 12;
        }
        if tw2 > 0 {
            let ta = if active { A_TITLE_ACTIVE } else { A_PANEL };
            ui.put(y, x + 3, ' ' as u32, ta);
            ui.text(y, x + 4, tw2, &self.path, ta, T_LEFT | T_TRIM_START);
            ui.put(y, x + 4 + tw2, ' ' as u32, ta);
        }

        // Column headers, with the sort order indicator (".n" = by name).
        let hdr = [if self.reverse { b'\'' } else { b'.' }, sort_chars[self.sort as usize]];
        ui.text(y + 1, nx, nw, b"", A_HEADER, T_LEFT);
        ui.puts(y + 1, nx + (nw - 4 + 1) / 2, b"Name", A_HEADER);
        ui.puts(y + 1, nx, &hdr, A_HEADER);
        if sw > 0 {
            ui.text(y + 1, sx, sw, b"Size", A_HEADER, T_CENTER);
        }
        if tw > 0 {
            ui.text(y + 1, tx, tw, b"Modify time", A_HEADER, T_CENTER);
        }

        // Column dividers run from the header to the separator.
        for r in y + 1..y + 2 + rows {
            if sw > 0 {
                ui.put(r, sx - 1, BOX_V, A_PANEL);
            }
            if tw > 0 {
                ui.put(r, tx - 1, BOX_V, A_PANEL);
            }
        }

        let mut r = 0;
        while r < rows && self.top + r < self.n() {
            let idx = self.top + r;
            self.draw_entry(ui, &c, y + 2 + r, idx as usize, active && idx == self.cur);
            r += 1;
        }

        self.draw_separator(ui, y + h - 3);
        self.draw_mini_status(ui, y + h - 2);
        self.draw_free_space(ui, y + h - 1);
    }
}
