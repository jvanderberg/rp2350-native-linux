// SPDX-License-Identifier: MIT
//! The keyboard and the pointer, from Linux's input devices
//! (/dev/input/event*: on the board, one for all the USB keyboards and one
//! for all the mice): a thread per device sends its events as messages,
//! and `State` makes X input of them while the display is the server's.
//!
//! - Keys: X keycodes are evdev codes plus 8 (`keymap`); the modifiers
//!   are kept from the keys, Caps Lock a toggle.
//! - Alt-Fn (or Ctrl-Alt-Fn) shows console n, as on a text console. The
//!   modifiers are followed on the other consoles too (`HELD`), without
//!   waking the server: an Alt held through a switch back here (Alt-F2
//!   there, then F3) still makes Alt-Fn.
//! - The mouse: relative motion moves the pointer, inside the screen; its
//!   left, middle and right buttons are X's 1, 2 and 3, the wheel 4 and 5.

use crate::net::{Msg, Notify};
use crate::server::Server;
use std::io::Read;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_WHEEL: u16 = 8;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;

/// The modifier keys, left and right: Shift, Ctrl, Alt, Super. Bit i of
/// `HELD` is `MODS[i]`.
const MODS: [u16; 8] = [42, 54, 29, 97, 56, 100, 125, 126];

/// The modifiers held now, on whichever console is on view: the input
/// threads follow them while another console has the keys, so that
/// `State` starts from them when the display is the server's again.
static HELD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// A key event's effect on `HELD`.
fn follow(ty: u16, code: u16, value: i32) {
    use std::sync::atomic::Ordering::Relaxed;
    if ty != EV_KEY || value == 2 {
        return;
    }
    if let Some(i) = MODS.iter().position(|&m| m == code) {
        if value != 0 {
            HELD.fetch_or(1 << i, Relaxed);
        } else {
            HELD.fetch_and(!(1 << i), Relaxed);
        }
    }
}

/// A thread for each input device, sending its events.
pub fn start(notify: Notify) {
    let Ok(dir) = std::fs::read_dir("/dev/input") else {
        return;
    };
    for e in dir.flatten() {
        if !e.file_name().to_string_lossy().starts_with("event") {
            continue;
        }
        let Ok(mut f) = std::fs::File::open(e.path()) else {
            continue;
        };
        let notify = notify.clone();
        crate::net::spawn(move || {
            // struct input_event on 32-bit Linux: seconds and microseconds
            // (u32 each), type, code (u16), value (i32)
            let mut b = [0u8; 16 * 16];
            while let Ok(n) = f.read(&mut b) {
                if n == 0 {
                    return;
                }
                // another console on view: its keys aren't the server's,
                // but the modifiers held are followed
                let active = crate::glass::ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
                for ev in b[..n - n % 16].chunks(16) {
                    let ty = u16::from_le_bytes([ev[8], ev[9]]);
                    let code = u16::from_le_bytes([ev[10], ev[11]]);
                    let value = i32::from_le_bytes([ev[12], ev[13], ev[14], ev[15]]);
                    follow(ty, code, value);
                    if active {
                        notify(Msg::Input(ty, code, value));
                    }
                }
            }
        });
    }
}

#[derive(Default)]
pub struct State {
    shift: [bool; 2],
    ctrl: [bool; 2],
    alt: [bool; 2],
    sup: [bool; 2],
    caps: bool,
    /// Pointer motion not yet sent (up to the next EV_SYN).
    dx: i32,
    dy: i32,
}

impl State {
    fn mods(&self) -> u16 {
        let any = |k: [bool; 2]| k[0] || k[1];
        (any(self.shift) as u16)
            | (self.caps as u16) << 1
            | (any(self.ctrl) as u16) << 2
            | (any(self.alt) as u16) << 3
            | (any(self.sup) as u16) << 6
    }

    /// The modifiers as held now (the display taken again: keys pressed
    /// and let go on another console, `HELD`).
    pub fn reset(&mut self) {
        let h = HELD.load(std::sync::atomic::Ordering::Relaxed);
        let held = |i: usize| [h >> i & 1 != 0, h >> (i + 1) & 1 != 0];
        *self = State {
            shift: held(0),
            ctrl: held(2),
            alt: held(4),
            sup: held(6),
            caps: self.caps,
            ..State::default()
        };
    }

    /// One event; returns the console to show, for Alt-Fn.
    pub fn event(
        &mut self,
        srv: &mut Server,
        glass: &mut crate::glass::Glass,
        ty: u16,
        code: u16,
        value: i32,
    ) -> Option<u32> {
        match (ty, code) {
            (EV_REL, REL_X) => self.dx += value,
            (EV_REL, REL_Y) => self.dy += value,
            (EV_REL, REL_WHEEL) if value != 0 => {
                self.flush(srv, glass);
                let b = if value > 0 { 4 } else { 5 };
                let top = srv.input.ptr_top;
                srv.input_button(top, b, true);
                srv.input_button(top, b, false);
            }
            (EV_SYN, _) => self.flush(srv, glass),
            (EV_KEY, BTN_LEFT | BTN_RIGHT | BTN_MIDDLE) if value != 2 => {
                self.flush(srv, glass);
                let b = match code {
                    BTN_LEFT => 1,
                    BTN_MIDDLE => 2,
                    _ => 3,
                };
                srv.input_mods(self.mods());
                let top = srv.input.ptr_top;
                srv.input_button(top, b, value == 1);
            }
            (EV_KEY, c) if c < 256 => {
                let down = value != 0;
                match c {
                    42 => self.shift[0] = down,
                    54 => self.shift[1] = down,
                    29 => self.ctrl[0] = down,
                    97 => self.ctrl[1] = down,
                    56 => self.alt[0] = down,
                    100 => self.alt[1] = down,
                    125 => self.sup[0] = down,
                    126 => self.sup[1] = down,
                    58 if value == 1 => self.caps = !self.caps,
                    _ => {}
                }
                // Alt-Fn: console n
                let alt = self.alt[0] || self.alt[1];
                let f = match c {
                    59..=68 => Some(u32::from(c) - 58),
                    87 => Some(11),
                    88 => Some(12),
                    _ => None,
                };
                if let (true, Some(n), 1) = (alt, f, value) {
                    return Some(n);
                }
                let kc = (c + 8) as u8;
                srv.input_mods(self.mods());
                match value {
                    0 => srv.input_key(kc, false),
                    1 => srv.input_key(kc, true),
                    _ => srv.input_key_repeat(kc),
                }
            }
            _ => {}
        }
        None
    }

    /// The motion so far, sent.
    fn flush(&mut self, srv: &mut Server, glass: &mut crate::glass::Glass) {
        if (self.dx, self.dy) == (0, 0) {
            return;
        }
        let (x, y) = srv.input.ptr;
        let x = (x + self.dx as f64).clamp(0.0, (srv.screen_w - 1) as f64);
        let y = (y + self.dy as f64).clamp(0.0, (srv.screen_h - 1) as f64);
        (self.dx, self.dy) = (0, 0);
        crate::control::pointer_to(srv, x, y);
        glass.pointer(x as i32, y as i32);
    }
}
