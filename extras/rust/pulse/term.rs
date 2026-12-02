//! term.rs - the terminal, after ../../lib/ansi.h: raw keyboard input, the
//! alternate screen, a hidden cursor, an output buffer written with one
//! write() per frame, and a clean restore on exit or a signal.

use crate::os;
use crate::sys;

/// Set by SIGINT, SIGTERM, SIGHUP and the q key: leave the main loop.
pub static mut QUIT: bool = false;
/// Set by SIGWINCH: the terminal changed size.
pub static mut RESIZED: bool = false;

extern "C" fn on_quit(_sig: i32) {
    unsafe { QUIT = true };
}

extern "C" fn on_winch(_sig: i32) {
    unsafe { RESIZED = true };
}

pub fn quit_requested() -> bool {
    unsafe { QUIT }
}

pub fn request_quit() {
    unsafe { QUIT = true };
}

/// True once after each SIGWINCH.
pub fn take_resized() -> bool {
    unsafe {
        let r = RESIZED;
        RESIZED = false;
        r
    }
}

fn on_signal(sig: i32, handler: extern "C" fn(i32)) {
    let sa = os::Sigaction::new(handler);
    unsafe { os::sigaction(sig, &sa, std::ptr::null_mut()) };
}

pub fn watch_resize() {
    on_signal(os::SIGWINCH, on_winch);
}

pub struct Term {
    buf: Vec<u8>,
    saved: os::Termios,
    raw: bool,
}

impl Term {
    pub fn new() -> Term {
        Term { buf: Vec::with_capacity(4096), saved: os::Termios::zero(), raw: false }
    }

    pub fn flush(&mut self) {
        let mut off = 0;
        while off < self.buf.len() {
            let rest = &self.buf[off..];
            let n = unsafe { os::write(1, rest.as_ptr(), rest.len()) };
            if n <= 0 {
                break;
            }
            off += n as usize;
        }
        self.buf.clear();
    }

    pub fn put(&mut self, s: &[u8]) {
        self.buf.extend_from_slice(s);
    }

    pub fn str(&mut self, s: &str) {
        self.put(s.as_bytes());
    }

    pub fn num(&mut self, mut v: u32) {
        let mut tmp = [0u8; 12];
        let mut i = tmp.len();
        loop {
            i -= 1;
            tmp[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        self.put(&tmp[i..]);
    }

    /// Move the cursor (1-based row and column).
    pub fn goto(&mut self, row: i32, col: i32) {
        self.str("\x1b[");
        self.num(row as u32);
        self.put(b";");
        self.num(col as u32);
        self.put(b"H");
    }

    /// Set the xterm-256 background colour.
    pub fn bg(&mut self, color: i32) {
        self.str("\x1b[48;5;");
        self.num(color as u32);
        self.put(b"m");
    }

    pub fn fg(&mut self, color: i32) {
        self.str("\x1b[38;5;");
        self.num(color as u32);
        self.put(b"m");
    }

    pub fn reset(&mut self) {
        self.str("\x1b[0m");
    }

    pub fn begin(&mut self) {
        on_signal(os::SIGINT, on_quit);
        on_signal(os::SIGTERM, on_quit);
        on_signal(os::SIGHUP, on_quit);

        if unsafe { os::isatty(0) } != 0 && unsafe { os::tcgetattr(0, &mut self.saved) } == 0 {
            let mut raw = self.saved;
            raw.lflag &= !(os::ICANON | os::ECHO);
            raw.cc[os::VMIN] = 0;
            raw.cc[os::VTIME] = 0;
            unsafe { os::tcsetattr(0, os::TCSANOW, &raw) };
            self.raw = true;
        } else {
            // Piped input: make reads non-blocking instead.
            let fl = unsafe { os::fcntl(0, os::F_GETFL, 0) };
            if fl >= 0 {
                unsafe { os::fcntl(0, os::F_SETFL, fl | os::O_NONBLOCK) };
            }
        }

        // Alternate screen, hide cursor, clear.
        self.str("\x1b[?1049h\x1b[?25l\x1b[0m\x1b[2J");
        self.flush();
    }

    pub fn end(&mut self) {
        self.str("\x1b[0m\x1b[?25h\x1b[?1049l");
        self.flush();
        if self.raw {
            unsafe { os::tcsetattr(0, os::TCSANOW, &self.saved) };
        }
    }
}

/// The terminal's (cols, rows): the tty's size, else $COLUMNS and $LINES,
/// else 80x24.
pub fn size() -> (i32, i32) {
    let mut ws = os::Winsize { row: 0, col: 0, xpixel: 0, ypixel: 0 };
    if unsafe { os::ioctl(1, os::TIOCGWINSZ, &mut ws) } == 0 && ws.col > 0 && ws.row > 0 {
        return (ws.col as i32, ws.row as i32);
    }
    let mut cols = 80;
    let mut rows = 24;
    if let Ok(c) = std::env::var("COLUMNS") {
        let v = sys::atoi(c.as_bytes());
        if v > 0 {
            cols = v as i32;
        }
    }
    if let Ok(r) = std::env::var("LINES") {
        let v = sys::atoi(r.as_bytes());
        if v > 0 {
            rows = v as i32;
        }
    }
    (cols, rows)
}

/// Non-blocking: the next input byte, or None.
pub fn read_byte() -> Option<u8> {
    let mut c = [0u8; 1];
    if unsafe { os::read(0, c.as_mut_ptr(), 1) } == 1 {
        Some(c[0])
    } else {
        None
    }
}

/// Wait up to ms milliseconds for input (or a signal).
pub fn wait_input(ms: i32) {
    let mut pfd = os::Pollfd { fd: 0, events: os::POLLIN, revents: 0 };
    unsafe { os::poll(&mut pfd, 1, ms) };
}
