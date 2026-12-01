//! dialog.rs - mc-style modal dialogs.
//!
//! A dialog is a grey (or, for errors and deletes, red) box with an inset
//! frame, a centred title and a drop shadow:
//!
//!    ┌──────── Create a new Directory ────────┐
//!    │ Enter directory name:                  │   Label
//!    │ [input field.......................]   │   Input
//!    ├────────────────────────────────────────┤   HLine
//!    │          [< OK >] [ Cancel ]           │   Button x2
//!    └────────────────────────────────────────┘
//!
//! Build one with Dialog::new() and the adders (positions are relative to
//! the dialog's top-left corner), then ui.dlg_run() it. The helpers at the
//! bottom cover the common cases in one call.
//!
//! Open dialogs form a stack (ui.dlgs) so that one shown on top of another
//! (an "overwrite?" question over a copy progress box) repaints correctly.

use crate::keys::*;
use crate::screen::*;
use crate::skin::*;
use crate::util::{utf8_len, utf8_next};

#[derive(Clone, Copy, PartialEq)]
pub enum W {
    Label,
    Input,
    Button,
    HLine,
    Gauge,
    List,
}

// Colour schemes
pub const DLG_NORMAL: i32 = 0; // black on grey
pub const DLG_ERROR: i32 = 1; // white on red: errors, deletes
pub const DLG_MENU: i32 = 2; // white on cyan, like a menu: the user menu

const WF_DEFAULT: i32 = 1; // button: chosen by Enter, drawn as "[< OK >]"
const WF_CENTER: i32 = 2; // label: centred between the frame sides

pub struct Widget {
    pub kind: W,
    pub y: i32,
    pub x: i32,
    pub w: i32,
    pub text: Vec<u8>, // label text or button caption; '&' marks the hotkey
    pub flags: i32,
    pub id: i32,     // button: the value dlg_run() returns
    pub buf: Vec<u8>, // input: the text being edited
    pub cap: usize,  // input: room for buf, counting C's NUL
    pub pos: i32,    // input: cursor byte; list: selection
    pub scroll: i32, // input: first shown byte; list: first row
    pub changed: bool, // input: edited yet? (else typing replaces)
    pub value: i32,  // gauge: 0..1000
    pub items: Vec<Vec<u8>>, // list: the rows
    pub hotkeys: Vec<u8>,    // list: one hotkey character per row
    pub h: i32,      // list: visible rows
}

pub struct Dialog {
    pub title: Vec<u8>,
    pub y: i32,
    pub x: i32,
    pub h: i32,
    pub w: i32,
    pub scheme: i32,
    pub focus: i32,
    pub wd: Vec<Widget>,
}

/// The colour set of a dialog: normal, hot, focus, hotfocus, title.
fn colors_of(scheme: i32) -> [i32; 5] {
    if scheme == DLG_ERROR {
        [A_ERR, A_ERR_HOT, A_ERR_FOCUS, A_ERR_HOTFOCUS, A_ERR_TITLE]
    } else if scheme == DLG_MENU {
        [A_MENU, A_MENU_HOT, A_MENU_HOTSEL, A_MENU_HOTSEL, A_MENU_HOT]
    } else {
        [A_DLG, A_DLG_HOT, A_DLG_FOCUS, A_DLG_HOTFOCUS, A_DLG_TITLE]
    }
}

/// Width of a caption on screen, without its '&' marker.
pub fn caption_len(s: &[u8]) -> i32 {
    utf8_len(s) - if s.contains(&b'&') { 1 } else { 0 }
}

fn button_width(label: &[u8], is_default: bool) -> i32 {
    caption_len(label) + if is_default { 6 } else { 4 }
}

fn hotkey_of(s: &[u8]) -> i32 {
    match s.iter().position(|&c| c == b'&') {
        Some(i) if i + 1 < s.len() => s[i + 1] as i32,
        _ => 0,
    }
}

/// Columns occupied by bytes [from, to) of a UTF-8 string.
fn cols_between(s: &[u8], from: i32, to: i32) -> i32 {
    let mut n = 0;
    let mut i = from;
    while i < to {
        if s[i as usize] & 0xC0 != 0x80 {
            n += 1;
        }
        i += 1;
    }
    n
}

fn is_cont(s: &[u8], i: i32) -> bool {
    (i as usize) < s.len() && s[i as usize] & 0xC0 == 0x80
}

impl Dialog {
    pub fn new(title: &[u8], h: i32, w: i32, scheme: i32) -> Dialog {
        Dialog { title: title.to_vec(), y: 0, x: 0, h, w, scheme, focus: -1, wd: Vec::new() }
    }

    fn add(&mut self, kind: W, y: i32, x: i32, w: i32) -> usize {
        self.wd.push(Widget {
            kind,
            y,
            x,
            w,
            text: Vec::new(),
            flags: 0,
            id: 0,
            buf: Vec::new(),
            cap: 0,
            pos: 0,
            scroll: 0,
            changed: false,
            value: 0,
            items: Vec::new(),
            hotkeys: Vec::new(),
            h: 0,
        });
        self.wd.len() - 1
    }

    pub fn label(&mut self, y: i32, text: &[u8], center: bool) -> usize {
        let w = self.w - 6;
        let i = self.add(W::Label, y, 3, w);
        self.wd[i].text = text.to_vec();
        self.wd[i].flags = if center { WF_CENTER } else { 0 };
        i
    }

    pub fn input(&mut self, y: i32, buf: &[u8], cap: usize) -> usize {
        let w = self.w - 6;
        let i = self.add(W::Input, y, 3, w);
        self.wd[i].buf = buf.to_vec();
        self.wd[i].cap = cap;
        self.wd[i].pos = buf.len() as i32;
        i
    }

    pub fn gauge(&mut self, y: i32) -> usize {
        let w = self.w - 6;
        self.add(W::Gauge, y, 3, w)
    }

    /// A scrolling list of rows, `h` of them visible; Enter or a row's
    /// hotkey ends dlg_run() with the list's id, the row is in .pos.
    pub fn list_box(&mut self, y: i32, h: i32, items: Vec<Vec<u8>>, hotkeys: Vec<u8>) -> usize {
        let w = self.w - 6;
        let i = self.add(W::List, y, 3, w);
        self.wd[i].h = h;
        self.wd[i].items = items;
        self.wd[i].hotkeys = hotkeys;
        i
    }

    pub fn hline(&mut self, y: i32) {
        let w = self.w - 2;
        self.add(W::HLine, y, 1, w);
    }

    /// A centred row of buttons, ids 0..n-1, `gap` spaces apart.
    pub fn buttons(&mut self, y: i32, gap: i32, labels: &[&str], def: i32) {
        let n = labels.len() as i32;
        let mut total = gap * (n - 1);
        for (i, l) in labels.iter().enumerate() {
            total += button_width(l.as_bytes(), i as i32 == def);
        }
        let mut x = (self.w - total) / 2;
        for (i, l) in labels.iter().enumerate() {
            let bw = button_width(l.as_bytes(), i as i32 == def);
            let k = self.add(W::Button, y, x, bw);
            self.wd[k].text = l.as_bytes().to_vec();
            self.wd[k].id = i as i32;
            self.wd[k].flags = if i as i32 == def { WF_DEFAULT } else { 0 };
            x += bw + gap;
        }
    }

    fn focusable(&self, i: usize) -> bool {
        let k = self.wd[i].kind;
        k == W::Input || k == W::Button || k == W::List
    }

    /// Move focus to the next (dir 1) or previous (-1) focusable widget;
    /// with buttons_only, stay among the buttons.
    fn move_focus(&mut self, dir: i32, buttons_only: bool) {
        let n = self.wd.len() as i32;
        let mut f = self.focus;
        for _ in 0..n {
            f = (f + dir + n) % n;
            if self.focusable(f as usize) && (!buttons_only || self.wd[f as usize].kind == W::Button) {
                self.focus = f;
                return;
            }
        }
    }

    fn default_button(&self) -> i32 {
        let mut first = -1;
        for w in self.wd.iter() {
            if w.kind == W::Button {
                if w.flags & WF_DEFAULT != 0 {
                    return w.id;
                }
                if first < 0 {
                    first = w.id;
                }
            }
        }
        first
    }

    /// A button whose hotkey is `k` (case-insensitive), or -1.
    fn button_for_hotkey(&self, k: i32) -> i32 {
        if k <= 0 || k > 255 {
            return -1;
        }
        for w in self.wd.iter() {
            if w.kind != W::Button {
                continue;
            }
            let h = hotkey_of(&w.text);
            if h != 0 && (h | 0x20) == (k | 0x20) {
                return w.id;
            }
        }
        -1
    }

    /// Mouse click: returns a button id, or -1 (possibly moving focus).
    fn click(&mut self, m: Mouse) -> i32 {
        if m.release || m.button != 0 {
            return -1;
        }
        let y = m.y - self.y;
        let x = m.x - self.x;
        for i in 0..self.wd.len() {
            let w = &mut self.wd[i];
            if w.kind == W::List && y >= w.y && y < w.y + w.h && x >= w.x && x < w.x + w.w {
                if ((w.scroll + y - w.y) as usize) < w.items.len() {
                    w.pos = w.scroll + y - w.y;
                    return w.id;
                }
                continue;
            }
            let k = w.kind;
            if !(k == W::Input || k == W::Button || k == W::List) || y != w.y || x < w.x || x >= w.x + w.w {
                continue;
            }
            if k == W::Button {
                let id = w.id;
                self.focus = i as i32;
                return id;
            }
            w.changed = true;
            w.pos = w.buf.len() as i32;
            self.focus = i as i32;
        }
        -1
    }
}

/// Keys for a focused list. Returns true if the key was used; sets
/// *result when a row was chosen.
fn list_key(w: &mut Widget, k: i32, result: &mut i32) -> bool {
    let n = w.items.len() as i32;
    match k {
        K_UP => w.pos -= 1,
        K_DOWN => w.pos += 1,
        K_PGUP => w.pos -= w.h - 1,
        K_PGDN => w.pos += w.h - 1,
        K_HOME => w.pos = 0,
        K_END => w.pos = n - 1,
        K_ENTER => {
            *result = w.id;
            return true;
        }
        _ => {
            if w.hotkeys.is_empty() || k <= ' ' as i32 || k > 255 {
                return false;
            }
            for i in 0..w.items.len() {
                if i < w.hotkeys.len() && w.hotkeys[i] as i32 == k {
                    w.pos = i as i32;
                    *result = w.id;
                    return true;
                }
            }
            return false;
        }
    }
    if w.pos >= n {
        w.pos = n - 1;
    }
    if w.pos < 0 {
        w.pos = 0;
    }
    true
}

/// Line editing for the focused input field.
fn edit_input(w: &mut Widget, k: i32) {
    let len = w.buf.len() as i32;
    if k >= 32 && k < 256 && k != K_BS {
        if !w.changed {
            // first key replaces the old text
            w.buf.clear();
            w.pos = 0;
            w.scroll = 0;
        }
        if w.buf.len() + 1 < w.cap {
            w.buf.insert(w.pos as usize, k as u8);
            w.pos += 1;
        }
        w.changed = true;
        return;
    }
    w.changed = true;
    match k {
        K_BS => {
            if w.pos > 0 {
                let mut start = w.pos - 1;
                while start > 0 && is_cont(&w.buf, start) {
                    start -= 1;
                }
                w.buf.drain(start as usize..w.pos as usize);
                w.pos = start;
            }
        }
        K_DEL => {
            if w.pos < len {
                let mut end = w.pos + 1;
                while is_cont(&w.buf, end) {
                    end += 1;
                }
                w.buf.drain(w.pos as usize..end as usize);
            }
        }
        K_LEFT => {
            while w.pos > 0 {
                w.pos -= 1;
                if !is_cont(&w.buf, w.pos) {
                    break;
                }
            }
        }
        K_RIGHT => {
            if w.pos < len {
                w.pos += 1;
                while w.pos < len && is_cont(&w.buf, w.pos) {
                    w.pos += 1;
                }
            }
        }
        _ => {
            if k == K_HOME || k == k_ctrl(b'a') {
                w.pos = 0;
            } else if k == K_END || k == k_ctrl(b'e') {
                w.pos = len;
            } else if k == k_ctrl(b'k') {
                w.buf.truncate(w.pos as usize);
            } else if k == k_ctrl(b'u') {
                w.buf.clear();
                w.pos = 0;
            }
        }
    }
}

/// Text with the letter after '&' in the hotkey colour.
fn put_caption(ui: &mut Ui, y: i32, x: i32, s: &[u8], attr: i32, hot: i32) -> i32 {
    let mut x = x;
    let mut is_hot = 0;
    let mut i = 0;
    while i < s.len() {
        let c = utf8_next(s, &mut i);
        if c == '&' as u32 && is_hot == 0 {
            is_hot = 1;
            continue;
        }
        ui.put(y, x, c, if is_hot == 1 { hot } else { attr });
        x += 1;
        if is_hot == 1 {
            is_hot = 2;
        }
    }
    x
}

impl Ui {
    /// Centre on screen, slightly above the middle as mc does.
    fn place(&self, d: &mut Dialog) {
        if d.w > self.cols {
            d.w = self.cols;
        }
        if d.h > self.rows {
            d.h = self.rows;
        }
        d.x = (self.cols - d.w + 1) / 2;
        d.y = (self.rows - d.h) / 2 - 2;
        if d.y < 0 {
            d.y = 0;
        }
    }

    fn draw_input(&mut self, dy: i32, dx: i32, w: &mut Widget, focused: bool) {
        let y = dy + w.y;
        let x = dx + w.x;
        if w.pos < w.scroll {
            w.scroll = w.pos;
        }
        while cols_between(&w.buf, w.scroll, w.pos) >= w.w {
            w.scroll += 1;
            while is_cont(&w.buf, w.scroll) {
                w.scroll += 1;
            }
        }
        let shown = w.buf[w.scroll as usize..].to_vec();
        self.text(y, x, w.w, &shown, if w.changed { A_INPUT } else { A_INPUT_UNCH }, T_LEFT);
        if focused {
            let c = cols_between(&w.buf, w.scroll, w.pos);
            self.cursor(y, x + c);
        }
    }

    fn draw_gauge(&mut self, dy: i32, dx: i32, w: &Widget, normal: i32) {
        let y = dy + w.y;
        let x = dx + w.x;
        let bw = w.w - 7;
        if bw < 1 {
            return;
        }
        let fill = w.value * bw / 1000;
        self.put(y, x, '[' as u32, normal);
        for i in 0..bw {
            self.put(y, x + 1 + i, ' ' as u32, if i < fill { A_GAUGE } else { normal });
        }
        self.put(y, x + 1 + bw, ']' as u32, normal);
        let pct = format!("{:>3}%", w.value / 10);
        self.puts(y, x + bw + 3, pct.as_bytes(), normal);
    }

    fn dlg_draw(&mut self, d: &mut Dialog) {
        let c = colors_of(d.scheme);
        self.fill(d.y, d.x, d.h, d.w, ' ' as u32, c[0]);
        self.draw_box(d.y + 1, d.x + 1, d.h - 2, d.w - 2, c[0]);
        if !d.title.is_empty() {
            let tl = utf8_len(&d.title) + 2;
            let tx = d.x + (d.w - tl) / 2;
            self.put(d.y + 1, tx, ' ' as u32, c[4]);
            self.puts(d.y + 1, tx + 1, &d.title, c[4]);
            self.put(d.y + 1, tx + tl - 1, ' ' as u32, c[4]);
        }
        let (dy, dx) = (d.y, d.x);
        for i in 0..d.wd.len() {
            let focused = i as i32 == d.focus;
            let w = &mut d.wd[i];
            let y = dy + w.y;
            let x = dx + w.x;
            match w.kind {
                W::Label => {
                    if w.flags & WF_CENTER != 0 {
                        // centred between the frame
                        self.text(y, x - 1, w.w + 2, &w.text, c[0], T_CENTER);
                    } else {
                        self.text(y, x, w.w, &w.text, c[0], T_LEFT);
                    }
                }
                W::Input => self.draw_input(dy, dx, w, focused),
                W::HLine => {
                    self.put(y, x, BOX_LT, c[0]);
                    self.hline(y, x + 1, w.w - 2, BOX_H, c[0]);
                    self.put(y, x + w.w - 1, BOX_RT, c[0]);
                }
                W::Gauge => self.draw_gauge(dy, dx, w, c[0]),
                W::List => {
                    if w.pos < w.scroll {
                        w.scroll = w.pos;
                    }
                    if w.pos >= w.scroll + w.h {
                        w.scroll = w.pos - w.h + 1;
                    }
                    for r in 0..w.h {
                        let idx = w.scroll + r;
                        let a = if idx == w.pos { c[2] } else { c[0] };
                        if (idx as usize) < w.items.len() {
                            let item = w.items[idx as usize].clone();
                            self.text(y + r, x, w.w, &item, a, T_LEFT);
                        } else {
                            self.text(y + r, x, w.w, b"", a, T_LEFT);
                        }
                    }
                }
                W::Button => {
                    let a = if focused { c[2] } else { c[0] };
                    let h = if focused { c[3] } else { c[1] };
                    let def = w.flags & WF_DEFAULT != 0;
                    let x = self.puts(y, x, if def { b"[< " } else { b"[ " }, a);
                    let x = put_caption(self, y, x, &w.text, a, h);
                    self.puts(y, x, if def { b" >]" } else { b" ]" }, a);
                }
            }
        }
        self.shadow(d.y, d.x, d.h, d.w);
    }

    /// Non-modal display for progress boxes: show (on top of the stack),
    /// then change it through ui.dlgs, redraw, and hide.
    pub fn dlg_show(&mut self, d: Dialog) -> usize {
        self.begin_modal();
        let mut d = d;
        self.place(&mut d);
        self.dlgs.push(d);
        self.dlgs.len() - 1
    }

    /// Take the top dialog off the screen.
    pub fn dlg_hide(&mut self) -> Dialog {
        let d = self.dlgs.pop().unwrap();
        self.end_modal();
        d
    }

    /// What the dialogs are drawn over + every shown dialog, no flush.
    pub fn dlg_paint(&mut self) {
        self.paint_bg();
        self.cursor(-1, 0);
        let mut ds = std::mem::take(&mut self.dlgs);
        for d in ds.iter_mut() {
            self.place(d);
            self.dlg_draw(d);
        }
        self.dlgs = ds;
    }

    /// dlg_paint() and send it to the terminal.
    pub fn dlg_redraw(&mut self) {
        self.dlg_paint();
        self.flush();
    }

    /// Run modally. Returns the id of the button pressed (Enter in an
    /// input field presses the default button), or -1 for Esc; and the
    /// dialog, for the caller to read its fields.
    pub fn dlg_run(&mut self, d: Dialog) -> (i32, Dialog) {
        let mut d = d;
        let mut result = -2;
        let n = d.wd.len() as i32;
        if d.focus < 0 || d.focus >= n || !d.focusable(d.focus as usize) {
            d.focus = -1;
            for i in 0..d.wd.len() {
                // first input...
                if d.focus < 0 && (d.wd[i].kind == W::Input || d.wd[i].kind == W::List) {
                    d.focus = i as i32;
                }
            }
            for i in 0..d.wd.len() {
                // ...or default
                if d.focus < 0 && d.wd[i].kind == W::Button && d.wd[i].flags & WF_DEFAULT != 0 {
                    d.focus = i as i32;
                }
            }
            if d.focus < 0 {
                d.focus = n - 1;
                d.move_focus(1, false);
            }
        }
        self.dlg_show(d);

        while result == -2 {
            self.dlg_redraw();
            let k = self.key_get(-1);
            let m = self.mouse;
            let mut d = self.dlgs.pop().unwrap();
            let f = d.focus;
            let wkind = if f >= 0 { Some(d.wd[f as usize].kind) } else { None };
            if wkind == Some(W::List) && list_key(&mut d.wd[f as usize], k, &mut result) {
                self.dlgs.push(d);
                continue;
            }
            if k == K_NONE {
            } else if k == K_RESIZE {
                self.update_size();
            } else if k == K_QUIT || k == K_ESC || k == k_ctrl(b'c') || k == k_ctrl(b'g') || k == k_f(10) {
                result = -1;
            } else if k == K_MOUSE {
                let b = d.click(m);
                if b >= 0 {
                    result = b;
                }
            } else if k == K_TAB || k == K_DOWN {
                d.move_focus(1, false);
            } else if k == K_BTAB || k == K_UP {
                d.move_focus(-1, false);
            } else if k == K_ENTER {
                result = if wkind == Some(W::Button) { d.wd[f as usize].id } else { d.default_button() };
                if result < 0 {
                    result = -2;
                }
            } else if k & K_ALT != 0 {
                let b = d.button_for_hotkey(k & !K_ALT);
                if b >= 0 {
                    result = b;
                }
            } else if wkind == Some(W::Input) {
                edit_input(&mut d.wd[f as usize], k);
            } else if k == K_LEFT || k == K_RIGHT {
                d.move_focus(if k == K_LEFT { -1 } else { 1 }, true);
            } else {
                let b = d.button_for_hotkey(k);
                if b >= 0 {
                    result = b;
                }
            }
            self.dlgs.push(d);
        }
        let d = self.dlg_hide();
        (result, d)
    }

    // ---- ready-made dialogs ---------------------------------------------------

    /// Message with buttons, e.g. ["&Yes", "&No"]; returns the index chosen
    /// or -1. `msg` may hold several lines separated by '\n'.
    pub fn dlg_query(&mut self, title: &[u8], error: bool, def: i32, msg: &[u8], buttons: &[&str]) -> i32 {
        // rsc gap G224: no <[u8]>::split.
        let mut lines = crate::util::split_bytes(msg, b'\n');
        lines.truncate(16);
        let nl = lines.len() as i32;
        let mut inner = 0;
        for l in lines.iter() {
            if utf8_len(l) > inner {
                inner = utf8_len(l);
            }
        }
        let mut bw = 2 * (buttons.len() as i32 - 1);
        for b in buttons.iter() {
            bw += button_width(b.as_bytes(), false);
        }
        if bw > inner {
            inner = bw;
        }
        if !title.is_empty() && utf8_len(title) + 2 > inner {
            inner = utf8_len(title) + 2;
        }
        inner += 4;
        if inner + 4 > self.cols {
            inner = self.cols - 4;
        }
        let mut d = Dialog::new(title, nl + 6, inner + 4, if error { DLG_ERROR } else { DLG_NORMAL });
        for (i, l) in lines.iter().enumerate() {
            d.label(2 + i as i32, l, true);
        }
        d.hline(2 + nl);
        // mc's question boxes draw every button plainly ("[ Yes ]"); the
        // default one is simply the one that starts with the focus.
        d.buttons(3 + nl, 2, buttons, -1);
        for i in 0..d.wd.len() {
            if d.wd[i].kind == W::Button && d.wd[i].id == def {
                d.focus = i as i32;
            }
        }
        self.dlg_run(d).0
    }

    /// Pick one of `items` from a list box (cyan, like mc's user menu).
    /// hotkeys[i] selects row i directly. Returns the row, or -1. (Unused
    /// by mc, as in C, where xmc uses it.)
    #[allow(dead_code)]
    pub fn dlg_list(&mut self, title: &[u8], items: Vec<Vec<u8>>, hotkeys: Vec<u8>) -> i32 {
        let mut width = 0;
        for it in items.iter() {
            if utf8_len(it) > width {
                width = utf8_len(it);
            }
        }
        width += 2;
        if !title.is_empty() && utf8_len(title) + 6 > width {
            width = utf8_len(title) + 6;
        }
        width += 6;
        if width > self.cols - 2 {
            width = self.cols - 2;
        }
        let mut h = items.len() as i32;
        if h > self.rows - 6 {
            h = self.rows - 6;
        }
        if h < 1 {
            return -1;
        }
        let mut d = Dialog::new(title, h + 4, width, DLG_MENU);
        let w = d.list_box(2, h, items, hotkeys);
        let (r, d) = self.dlg_run(d);
        if r == 0 {
            d.wd[w].pos
        } else {
            -1
        }
    }

    /// A box with a single OK button.
    pub fn dlg_message(&mut self, title: &[u8], error: bool, msg: &[u8]) {
        self.dlg_query(title, error, 0, msg, &["&OK"]);
    }

    /// One-line text entry with OK / Cancel, editing `buf` in place (as in
    /// C, the edits stay even when cancelled). width 0 picks a default.
    /// Returns true if confirmed. `cap` limits it as C's buffer did.
    pub fn dlg_input_box(&mut self, title: &[u8], prompt: Option<&[u8]>, buf: &mut Vec<u8>, cap: usize, width: i32) -> bool {
        let mut width = if width <= 0 { 40 } else { width };
        if let Some(p) = prompt {
            if utf8_len(p) + 8 > width {
                width = utf8_len(p) + 8;
            }
        }
        if width > self.cols - 2 {
            width = self.cols - 2;
        }
        let mut d = Dialog::new(title, if prompt.is_some() { 8 } else { 7 }, width, DLG_NORMAL);
        let mut y = 2;
        if let Some(p) = prompt {
            d.label(y, p, false);
            y += 1;
        }
        let inp = d.input(y, buf, cap);
        y += 1;
        d.hline(y);
        y += 1;
        d.buttons(y, 1, &["&OK", "&Cancel"], 0);
        let (r, mut d) = self.dlg_run(d);
        *buf = std::mem::take(&mut d.wd[inp].buf);
        r == 0
    }
}
