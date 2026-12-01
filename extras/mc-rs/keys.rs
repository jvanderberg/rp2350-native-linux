//! keys.rs - decode terminal input into key codes.
//!
//! key_get() turns the terminal's byte stream (escape sequences from
//! xterm, the Linux console, vt100 and friends) into a single integer per
//! key. Plain characters are returned as their byte value.
//!
//! Bytes are read in chunks into a small buffer. An Esc that is not
//! followed by another byte within ESC_WAIT_MS is reported as a bare Esc;
//! otherwise the following bytes are parsed as a CSI ("\e[...") or SS3
//! ("\eO.") sequence, an SGR mouse report ("\e[<b;x;yM"), or Alt+key.

use crate::os;
use crate::screen::Ui;
use crate::sys;

pub const K_NONE: i32 = -1; // timeout: nothing was pressed
pub const K_TAB: i32 = 9;
pub const K_ENTER: i32 = 13;
pub const K_ESC: i32 = 27;
pub const K_BS: i32 = 127;

pub const K_UP: i32 = 0x100;
pub const K_DOWN: i32 = 0x101;
pub const K_LEFT: i32 = 0x102;
pub const K_RIGHT: i32 = 0x103;
pub const K_HOME: i32 = 0x104;
pub const K_END: i32 = 0x105;
pub const K_PGUP: i32 = 0x106;
pub const K_PGDN: i32 = 0x107;
pub const K_INS: i32 = 0x108;
pub const K_DEL: i32 = 0x109;
pub const K_CTRL_PGUP: i32 = 0x10A;
pub const K_CTRL_PGDN: i32 = 0x10B;
pub const K_BTAB: i32 = 0x10C; // shift-Tab
pub const K_MOUSE: i32 = 0x10D; // details are in ui.mouse
pub const K_RESIZE: i32 = 0x10E; // the terminal changed size
pub const K_QUIT: i32 = 0x10F; // end of input

pub const K_F1: i32 = 0x140; // K_F1 .. K_F1 + 11
pub const K_ALT: i32 = 0x1000; // or-ed with the key: Alt/Meta

pub fn k_f(n: i32) -> i32 {
    K_F1 + n - 1
}

pub fn k_ctrl(c: u8) -> i32 {
    (c & 0x1F) as i32
}

const ESC_WAIT_MS: i32 = 100;

/// How often a wait for a key looks at the terminal size, since there is
/// no SIGWINCH handler (rsc gap G226).
const SIZE_POLL_MS: i32 = 500;

impl Ui {
    /// Next input byte; -1 on timeout, -2 if the wait should be re-checked
    /// (the size changed, or the input ended).
    fn rd(&mut self, timeout_ms: i32) -> i32 {
        if self.ipos < self.ilen {
            let c = self.ibuf[self.ipos];
            self.ipos += 1;
            return c as i32;
        }
        let mut left = timeout_ms;
        loop {
            let slice = if left < 0 || left > SIZE_POLL_MS { SIZE_POLL_MS } else { left };
            // struct pollfd: int fd, short events (POLLIN = 1), short revents
            let mut pfd = [0u8, 0, 0, 0, 1, 0, 0, 0];
            let n = unsafe { os::poll(pfd.as_mut_ptr(), 1, slice) };
            if n < 0 {
                if sys::errno() == os::EINTR {
                    return -2;
                }
                return -1;
            }
            if n > 0 {
                break;
            }
            if self.term_size() != (self.rows, self.cols) {
                self.winch = true;
                return -2;
            }
            if left >= 0 {
                left -= slice;
                if left <= 0 {
                    return -1;
                }
            }
        }
        let n = unsafe { os::read(0, self.ibuf.as_mut_ptr(), 64) };
        if n <= 0 {
            let e = sys::errno();
            if n == 0 || (e != os::EINTR && e != os::EAGAIN) {
                self.quit = true; // the terminal went away
            }
            return -2;
        }
        self.ilen = n as usize;
        self.ipos = 1;
        self.ibuf[0] as i32
    }

    /// Byte inside an escape sequence: short wait, interruptions ignored.
    fn rd_seq(&mut self) -> i32 {
        loop {
            let c = self.rd(ESC_WAIT_MS);
            if c != -2 || self.quit {
                return c;
            }
        }
    }

    /// "\e[<b;x;yM" (press) or "...m" (release); the "\e[<" is consumed.
    fn decode_sgr_mouse(&mut self) -> i32 {
        let mut v = [0i32; 3];
        let mut n = 0;
        let mut c;
        loop {
            c = self.rd_seq();
            if c >= '0' as i32 && c <= '9' as i32 {
                if n < 3 {
                    v[n] = v[n] * 10 + (c - '0' as i32);
                }
            } else if c == ';' as i32 {
                n += 1;
            } else {
                break;
            }
        }
        if c != 'M' as i32 && c != 'm' as i32 {
            return K_NONE;
        }
        if v[0] & 32 != 0 {
            return K_NONE; // motion: not requested, ignore
        }
        self.mouse.button = v[0] & !(4 | 8 | 16); // strip shift/alt/ctrl
        self.mouse.x = v[1] - 1;
        self.mouse.y = v[2] - 1;
        self.mouse.release = c == 'm' as i32;
        K_MOUSE
    }

    /// After "\e[": parameters, then a final byte.
    fn decode_csi(&mut self) -> i32 {
        let mut p = [0i32; 4];
        let mut np = 0;
        let mut c = self.rd_seq();
        if c == '<' as i32 {
            return self.decode_sgr_mouse();
        }
        if c == '[' as i32 {
            // Linux console F1..F5: "\e[[A"
            c = self.rd_seq();
            return if c >= 'A' as i32 && c <= 'E' as i32 { k_f(c - 'A' as i32 + 1) } else { K_NONE };
        }
        while (c >= '0' as i32 && c <= '9' as i32) || c == ';' as i32 {
            if c == ';' as i32 {
                if np < 3 {
                    np += 1;
                }
            } else {
                p[np] = p[np] * 10 + (c - '0' as i32);
            }
            c = self.rd_seq();
        }
        if c < 0 {
            return K_NONE;
        }
        match c as u8 {
            b'A' => K_UP,
            b'B' => K_DOWN,
            b'C' => K_RIGHT,
            b'D' => K_LEFT,
            b'H' => K_HOME,
            b'F' => K_END,
            b'Z' => K_BTAB,
            b'P' | b'Q' | b'R' | b'S' => k_f(c - 'P' as i32 + 1), // "\e[1;2P" style
            b'~' => match p[0] {
                1 | 7 => K_HOME,
                2 => K_INS,
                3 => K_DEL,
                4 | 8 => K_END,
                5 => {
                    if p[1] == 5 {
                        K_CTRL_PGUP
                    } else {
                        K_PGUP
                    }
                }
                6 => {
                    if p[1] == 5 {
                        K_CTRL_PGDN
                    } else {
                        K_PGDN
                    }
                }
                11..=15 => k_f(p[0] - 10),
                17..=21 => k_f(p[0] - 11),
                23 | 24 => k_f(p[0] - 12),
                _ => K_NONE,
            },
            _ => K_NONE,
        }
    }

    fn decode_escape(&mut self) -> i32 {
        let mut c = self.rd_seq();
        if c < 0 || c == 27 {
            return K_ESC; // lone Esc, or Esc Esc
        }
        if c == '[' as i32 {
            return self.decode_csi();
        }
        if c == 'O' as i32 {
            // SS3: vt100 keypad / F1-F4
            c = self.rd_seq();
            if c < 0 {
                return K_NONE;
            }
            return match c as u8 {
                b'A' => K_UP,
                b'B' => K_DOWN,
                b'C' => K_RIGHT,
                b'D' => K_LEFT,
                b'H' => K_HOME,
                b'F' => K_END,
                b'P' | b'Q' | b'R' | b'S' => k_f(c - 'P' as i32 + 1),
                _ => K_NONE,
            };
        }
        if c >= '0' as i32 && c <= '9' as i32 {
            // mc: Esc 1 = F1 ... Esc 0 = F10
            return k_f(if c == '0' as i32 { 10 } else { c - '0' as i32 });
        }
        if c == '\n' as i32 {
            c = K_ENTER;
        }
        if c == 8 {
            c = K_BS;
        }
        K_ALT | c
    }

    /// Wait up to timeout_ms (-1: forever) for a key. Returns K_NONE on
    /// timeout. Like mc, Esc followed by a digit gives F1..F10, which helps
    /// on terminals that eat the function keys.
    pub fn key_get(&mut self, timeout_ms: i32) -> i32 {
        let c;
        loop {
            if self.quit {
                return K_QUIT;
            }
            if self.winch {
                self.winch = false;
                return K_RESIZE;
            }
            let r = self.rd(timeout_ms);
            if r == -2 {
                continue; // re-check the flags
            }
            if r == -1 {
                return K_NONE;
            }
            c = r;
            break;
        }
        if c == 27 {
            return self.decode_escape();
        }
        if c == 8 {
            return K_BS;
        }
        if c == '\n' as i32 {
            return K_ENTER;
        }
        c
    }
}
