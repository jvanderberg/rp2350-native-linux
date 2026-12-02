//! screen.rs - off-screen cell buffer, diff-based output, terminal modes.
//!
//! Everything is drawn into a back buffer of character cells. flush()
//! compares it with `front`, what the terminal is known to show, and sends
//! only the cells that changed, in one write. That keeps a full repaint
//! cheap on a slow serial or network link, so the rest of the program can
//! simply redraw the whole screen after every key press.
//!
//! Coordinates are 0-based (row y, column x). Drawing outside the screen
//! is silently clipped, so callers never need to range-check.
//!
//! The `Ui` also holds the keyboard state (keys.rs) and the stack of open
//! dialogs (dialog.rs), so one `&mut Ui` is all a module needs to draw and
//! to read keys.

use crate::dialog::Dialog;
use crate::os;
use crate::skin::*;
use crate::sys;
use crate::util::utf8_next;

// Box-drawing characters (Unicode code points).
pub const BOX_H: u32 = 0x2500; // ─
pub const BOX_V: u32 = 0x2502; // │
pub const BOX_TL: u32 = 0x250C; // ┌
pub const BOX_TR: u32 = 0x2510; // ┐
pub const BOX_BL: u32 = 0x2514; // └
pub const BOX_BR: u32 = 0x2518; // ┘
pub const BOX_LT: u32 = 0x251C; // ├
pub const BOX_RT: u32 = 0x2524; // ┤

// Set by the signal handlers; key_get turns them into K_RESIZE and K_QUIT.
pub static mut GOT_WINCH: bool = false;
pub static mut GOT_QUIT: bool = false;

extern "C" fn on_winch(_sig: i32) {
    unsafe { GOT_WINCH = true };
}

extern "C" fn on_quit(_sig: i32) {
    unsafe { GOT_QUIT = true };
}

// Flags for text(): alignment, and how to shorten text that is too long
// for its field.
pub const T_LEFT: i32 = 0;
pub const T_RIGHT: i32 = 1;
pub const T_CENTER: i32 = 2;
pub const T_TRIM_MID: i32 = 4; // "long_na~me.txt": mc's style for file names
pub const T_TRIM_START: i32 = 8; // "...tail/of/path": mc's style for paths

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {
    pub ch: u32,
    pub attr: u16,
}

/// The last mouse event (valid when key_get() returned K_MOUSE).
#[derive(Clone, Copy)]
pub struct Mouse {
    pub x: i32,
    pub y: i32,
    pub button: i32, // 0 left, 1 middle, 2 right, 64/65 wheel up/down
    pub release: bool,
}

pub struct Ui {
    pub rows: i32,
    pub cols: i32,
    back: Vec<Cell>,
    front: Vec<Cell>,
    want_y: i32,
    want_x: i32,
    shown_y: i32, // cursor as last sent (-2 unknown)
    shown_x: i32,
    need_clear: bool,
    is_open: bool,
    is_raw: bool,
    saved_tio: Vec<u8>,
    use_256: bool,
    out: Vec<u8>,

    // keys.rs
    pub ibuf: [u8; 64],
    pub ilen: usize,
    pub ipos: usize,
    pub mouse: Mouse,
    pub quit: bool,  // the terminal went away, or SIGTERM/SIGHUP
    pub winch: bool, // the terminal changed size

    // dialog.rs: the dialogs on screen, bottom first, and what they are
    // drawn over (see begin_modal)
    pub dlgs: Vec<Dialog>,
    modal_depth: i32,
    bg: Vec<Cell>,
    bg_rows: i32,
    bg_cols: i32,
}

impl Ui {
    pub fn new() -> Ui {
        Ui {
            rows: 24,
            cols: 80,
            back: Vec::new(),
            front: Vec::new(),
            want_y: -1,
            want_x: 0,
            shown_y: -2,
            shown_x: 0,
            need_clear: false,
            is_open: false,
            is_raw: false,
            saved_tio: vec![0u8; os::TERMIOS_SIZE + 64],
            use_256: true,
            out: Vec::with_capacity(8192),
            ibuf: [0u8; 64],
            ilen: 0,
            ipos: 0,
            mouse: Mouse { x: 0, y: 0, button: 0, release: false },
            quit: false,
            winch: false,
            dlgs: Vec::new(),
            modal_depth: 0,
            bg: Vec::new(),
            bg_rows: 0,
            bg_cols: 0,
        }
    }

    // ---- output buffer ------------------------------------------------------

    fn outs(&mut self, s: &[u8]) {
        self.out.extend_from_slice(s);
    }

    fn out_flush(&mut self) {
        let _ = sys::write_all(1, &self.out);
        self.out.clear();
    }

    fn out_goto(&mut self, y: i32, x: i32) {
        let s = format!("\x1b[{};{}H", y + 1, x + 1);
        self.outs(s.as_bytes());
    }

    /// Append the SGR parameters for one colour. `base` is 30 (fg) or 40 (bg).
    fn out_color(&mut self, c: i32, base: i32) {
        let s = if c == C_DEFAULT {
            format!(";{}", base + 9)
        } else if self.use_256 {
            format!(";{};5;{}", base + 8, PALETTE[c as usize])
        } else if c < 8 {
            format!(";{}", base + c)
        } else {
            format!(";{}", base + 60 + c - 8) // aixterm bright
        };
        self.outs(s.as_bytes());
    }

    fn out_attr(&mut self, a: i32) {
        self.outs(b"\x1b[0");
        self.out_color(a & 31, 30);
        self.out_color((a >> 5) & 31, 40);
        self.outs(b"m");
    }

    fn out_char(&mut self, c: u32) {
        let c = if c < 0x20 || c == 0x7F { '?' as u32 } else { c };
        crate::util::utf8_push(&mut self.out, c);
    }

    // ---- terminal modes -------------------------------------------------------

    fn set_raw(&mut self) {
        let mut t = self.saved_tio.clone();
        os::make_raw(&mut t);
        unsafe { os::tcsetattr(0, os::TCSAFLUSH, t.as_ptr()) };
        self.is_raw = true;
    }

    /// Alternate screen, no auto-wrap (so writing the bottom-right cell
    /// does not scroll), SGR mouse reporting.
    fn enter_fullscreen(&mut self) {
        self.outs(b"\x1b[?1049h\x1b[?7l\x1b[?1000h\x1b[?1006h\x1b[?25l\x1b[0m\x1b[2J");
        self.out_flush();
        self.shown_y = -2;
    }

    fn leave_fullscreen(&mut self) {
        self.outs(b"\x1b[0m\x1b[?1000l\x1b[?1006l\x1b[?7h\x1b[?25h\x1b[?1049l");
        self.out_flush();
    }

    /// Raw mode, alternate screen, mouse on. Err if not on a terminal.
    pub fn open(&mut self) -> Result<(), ()> {
        if unsafe { os::isatty(0) } == 0 || unsafe { os::isatty(1) } == 0 {
            return Err(());
        }
        if unsafe { os::tcgetattr(0, self.saved_tio.as_mut_ptr()) } != 0 {
            return Err(());
        }
        self.use_256 = match std::env::var("MC_16COLORS") {
            Ok(e) => e.is_empty() || e.as_bytes()[0] == b'0',
            Err(_) => true,
        };
        // A signal interrupts the poll() in key_get(), which then sees
        // the flag (poll is never restarted, even under signal()'s
        // SA_RESTART).
        unsafe {
            os::signal_fn(os::SIGWINCH, on_winch);
            os::signal_fn(os::SIGTERM, on_quit);
            os::signal_fn(os::SIGHUP, on_quit);
            os::signal(os::SIGPIPE, 1);
        }
        self.set_raw();
        self.enter_fullscreen();
        self.is_open = true;
        self.update_size();
        self.invalidate();
        Ok(())
    }

    /// Undo open(); safe to call twice.
    pub fn close(&mut self) {
        if !self.is_open {
            return;
        }
        self.leave_fullscreen();
        if self.is_raw {
            unsafe { os::tcsetattr(0, os::TCSAFLUSH, self.saved_tio.as_ptr()) };
        }
        self.is_raw = false;
        self.is_open = false;
    }

    /// Give the terminal back to a child program.
    pub fn suspend(&mut self) {
        self.leave_fullscreen();
        unsafe { os::tcsetattr(0, os::TCSAFLUSH, self.saved_tio.as_ptr()) };
        self.is_raw = false;
    }

    /// Take it back and schedule a full repaint.
    pub fn resume(&mut self) {
        self.set_raw();
        self.enter_fullscreen();
        self.update_size();
        self.invalidate();
    }

    /// The terminal's size, or 24x80.
    pub fn term_size(&self) -> (i32, i32) {
        let mut ws = [0u8; 16];
        if unsafe { os::ioctl(1, os::TIOCGWINSZ, ws.as_mut_ptr()) } == 0 {
            let (r, c) = os::winsize(&ws);
            if r > 0 && c > 0 {
                return (r, c);
            }
        }
        (24, 80)
    }

    /// Re-read the size; true if it changed.
    pub fn update_size(&mut self) -> bool {
        let (rows, cols) = self.term_size();
        if !self.back.is_empty() && rows == self.rows && cols == self.cols {
            return false;
        }
        self.rows = rows;
        self.cols = cols;
        let n = (rows * cols) as usize;
        let blank = Cell { ch: ' ' as u32, attr: A_SHELL as u16 };
        self.back = vec![blank; n];
        self.front = vec![blank; n];
        self.invalidate();
        true
    }

    /// Forget what the terminal shows (Ctrl-L).
    pub fn invalidate(&mut self) {
        for c in self.front.iter_mut() {
            c.ch = 0;
            c.attr = 0xFFFF; // matches no real attribute
        }
        self.need_clear = true;
        self.shown_y = -2;
    }

    // ---- drawing --------------------------------------------------------------

    pub fn put(&mut self, y: i32, x: i32, ch: u32, attr: i32) {
        if y < 0 || y >= self.rows || x < 0 || x >= self.cols {
            return;
        }
        let i = (y * self.cols + x) as usize;
        self.back[i] = Cell { ch, attr: attr as u16 };
    }

    /// Draw a UTF-8 string; returns the column after it.
    pub fn puts(&mut self, y: i32, x: i32, s: &[u8], attr: i32) -> i32 {
        let mut x = x;
        let mut i = 0;
        while i < s.len() {
            let c = utf8_next(s, &mut i);
            self.put(y, x, c, attr);
            x += 1;
        }
        x
    }

    /// `s` in a field of `w` columns: padded, aligned and shortened as `how` says.
    pub fn text(&mut self, y: i32, x: i32, w: i32, s: &[u8], attr: i32, how: i32) {
        if w <= 0 {
            return;
        }
        let w = (if w > 512 { 512 } else { w }) as usize;
        let mut cp = crate::util::utf8_decode(s);
        cp.truncate(512);
        let n = cp.len();
        let fit: Vec<u32> = if n <= w {
            cp
        } else if how & T_TRIM_MID != 0 {
            // keep the start and the end, with a '~' where text was cut
            let tail = (w - 1) / 2;
            let head = w - 1 - tail;
            let mut f = cp[..head].to_vec();
            f.push('~' as u32);
            f.extend_from_slice(&cp[n - tail..]);
            f
        } else if how & T_TRIM_START != 0 && w > 3 {
            let mut f = vec!['.' as u32; 3];
            f.extend_from_slice(&cp[n - (w - 3)..]);
            f
        } else {
            cp[..w].to_vec()
        };
        let pad = (w - fit.len()) as i32;
        let start = match how & 3 {
            T_RIGHT => pad,
            T_CENTER => pad / 2,
            _ => 0,
        };
        self.fill(y, x, 1, w as i32, ' ' as u32, attr);
        for (k, &c) in fit.iter().enumerate() {
            self.put(y, x + start + k as i32, c, attr);
        }
    }

    pub fn fill(&mut self, y: i32, x: i32, h: i32, w: i32, ch: u32, attr: i32) {
        for r in y..y + h {
            for c in x..x + w {
                self.put(r, c, ch, attr);
            }
        }
    }

    pub fn hline(&mut self, y: i32, x: i32, w: i32, ch: u32, attr: i32) {
        self.fill(y, x, 1, w, ch, attr);
    }

    pub fn draw_box(&mut self, y: i32, x: i32, h: i32, w: i32, attr: i32) {
        self.put(y, x, BOX_TL, attr);
        self.hline(y, x + 1, w - 2, BOX_H, attr);
        self.put(y, x + w - 1, BOX_TR, attr);
        for r in y + 1..y + h - 1 {
            self.put(r, x, BOX_V, attr);
            self.put(r, x + w - 1, BOX_V, attr);
        }
        self.put(y + h - 1, x, BOX_BL, attr);
        self.hline(y + h - 1, x + 1, w - 2, BOX_H, attr);
        self.put(y + h - 1, x + w - 1, BOX_BR, attr);
    }

    /// Darken the cells a window at (y, x, h, w) would shade: two columns
    /// on its right and one row below, offset like mc's shadows. The
    /// characters underneath stay visible, only their colour changes.
    pub fn shadow(&mut self, y: i32, x: i32, h: i32, w: i32) {
        for r in y + 1..=y + h {
            for c in x + 2..x + w + 2 {
                if r < y + h && c < x + w {
                    continue; // inside the window itself
                }
                if r >= 0 && r < self.rows && c >= 0 && c < self.cols {
                    let i = (r * self.cols + c) as usize;
                    self.back[i].attr = A_SHADOW as u16;
                }
            }
        }
    }

    /// Where to leave the cursor; y < 0 hides it.
    pub fn cursor(&mut self, y: i32, x: i32) {
        self.want_y = y;
        self.want_x = x;
    }

    pub fn flush(&mut self) {
        let mut attr: i32 = -1;
        let mut ty = -1;
        let mut tx = -1;
        let mut drew = false;
        if self.need_clear {
            self.outs(b"\x1b[0m\x1b[2J");
            self.need_clear = false;
        }
        for y in 0..self.rows {
            for x in 0..self.cols {
                let i = (y * self.cols + x) as usize;
                let b = self.back[i];
                if b == self.front[i] {
                    continue;
                }
                if !drew {
                    self.outs(b"\x1b[?25l"); // hide the cursor while painting
                    self.shown_y = -2;
                    drew = true;
                }
                if ty != y || tx != x {
                    self.out_goto(y, x);
                }
                if b.attr as i32 != attr {
                    attr = b.attr as i32;
                    self.out_attr(attr);
                }
                self.out_char(b.ch);
                self.front[i] = b;
                ty = y;
                tx = x + 1;
            }
        }
        if self.want_y != self.shown_y || self.want_x != self.shown_x {
            if self.want_y >= 0 {
                let (y, x) = (self.want_y, self.want_x);
                self.out_goto(y, x);
                self.outs(b"\x1b[?25h");
            } else {
                self.outs(b"\x1b[?25l");
            }
            self.shown_y = self.want_y;
            self.shown_x = self.want_x;
        }
        self.out_flush();
    }

    // ---- what modal windows are drawn over ------------------------------------

    /// A dialog or menu is about to open over what the back buffer holds.
    /// The C version repaints the screen underneath through a painter
    /// callback (app_draw) on every redraw; here the outermost modal window
    /// takes a copy of the back buffer instead, and paint_bg() puts it
    /// back. So the callers redraw first (App::do_command), and code that
    /// changes the screen underneath an open dialog redraws that part into
    /// the copy (swap_bg). A resize while a dialog is open keeps the old
    /// picture, where C would lay the main screen out again.
    pub fn begin_modal(&mut self) {
        if self.modal_depth == 0 {
            self.bg = self.back.clone();
            self.bg_rows = self.rows;
            self.bg_cols = self.cols;
        }
        self.modal_depth += 1;
    }

    pub fn end_modal(&mut self) {
        self.modal_depth -= 1;
        if self.modal_depth == 0 {
            self.paint_bg();
            self.bg = Vec::new();
        }
    }

    /// Exchange the back buffer and the copy that modal windows are drawn
    /// over, to draw into the copy; call it again to swap back. False (and
    /// nothing swapped) when no copy of the current size exists.
    pub fn swap_bg(&mut self) -> bool {
        if self.modal_depth == 0 || self.bg.len() != self.back.len() || self.bg_cols != self.cols {
            return false;
        }
        std::mem::swap(&mut self.back, &mut self.bg);
        true
    }

    /// Restore the picture the modal windows are drawn over.
    pub fn paint_bg(&mut self) {
        if self.bg_rows == self.rows && self.bg_cols == self.cols && self.bg.len() == self.back.len() {
            let bg = std::mem::take(&mut self.bg);
            self.back.copy_from_slice(&bg);
            self.bg = bg;
            return;
        }
        self.fill(0, 0, self.rows, self.cols, ' ' as u32, A_SHELL);
        let rows = if self.bg_rows < self.rows { self.bg_rows } else { self.rows };
        let cols = if self.bg_cols < self.cols { self.bg_cols } else { self.cols };
        for y in 0..rows {
            for x in 0..cols {
                let c = self.bg[(y * self.bg_cols + x) as usize];
                self.back[(y * self.cols + x) as usize] = c;
            }
        }
    }
}
