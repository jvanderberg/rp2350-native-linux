// SPDX-License-Identifier: MIT
//! The keyboard and the pointer, from Linux's input devices
//! (/dev/input/event*: on the board, one for all the USB keyboards and one
//! for all the mice): a single input thread polls the open devices and sends
//! their events as messages, and `State` makes X input of them while the
//! display is the server's.
//!
//! - Keys: X keycodes are evdev codes plus 8 (`keymap`); the modifiers
//!   are kept from the keys, Caps Lock a toggle.
//! - Alt-Fn (or Ctrl-Alt-Fn) shows console n, as on a text console. While
//!   another console is on view the input devices are closed so the kernel
//!   never wakes (and swaps in) an inactive server; on switch-back
//!   `EVIOCGKEY` reads the modifiers held now, so an Alt held through a
//!   switch back here (Alt-F2 there, then F3) still makes Alt-Fn.
//! - The mouse: relative motion moves the pointer, inside the screen; its
//!   left, middle and right buttons are X's 1, 2 and 3, the wheel 4 and 5.

use crate::net::{Msg, Notify};
use crate::server::Server;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::sync::{Mutex, OnceLock};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_WHEEL: u16 = 8;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;

/// `EVIOCGKEY(16)` (`_IOC(_IOC_READ, 'E', 0x18, 16)`): covers keycodes 0..127.
const EVIOCGKEY_16: libc::c_ulong = 0x8010_4518;

/// The modifier keys, left and right: Shift, Ctrl, Alt, Super. Bit i of
/// `HELD` is `MODS[i]`.
const MODS: [u16; 8] = [42, 54, 29, 97, 56, 100, 125, 126];

/// The modifiers held when the display was last acquired (`EVIOCGKEY`), so
/// `State::reset` starts from them when the display is the server's again.
static HELD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// `(ctrl_w, ack_r)` pipes to the single input thread.
static CTRL: OnceLock<Mutex<(libc::c_int, libc::c_int)>> = OnceLock::new();

fn open_devices() -> (Vec<File>, u8) {
    let mut files = Vec::new();
    let mut held = 0u8;
    let Ok(dir) = std::fs::read_dir("/dev/input") else {
        return (files, held);
    };
    for e in dir.flatten() {
        if !e.file_name().to_string_lossy().starts_with("event") {
            continue;
        }
        let Ok(f) = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(e.path())
        else {
            continue;
        };
        let mut bits = [0u8; 16];
        // SAFETY: EVIOCGKEY_16 writes at most 16 bytes into `bits`.
        if unsafe { libc::ioctl(f.as_raw_fd(), EVIOCGKEY_16 as _, bits.as_mut_ptr()) } >= 0 {
            for (i, &code) in MODS.iter().enumerate() {
                let c = usize::from(code);
                if (bits[c / 8] >> (c % 8)) & 1 != 0 {
                    held |= 1 << i;
                }
            }
        }
        files.push(f);
    }
    (files, held)
}

fn pipe_cloexec() -> Option<[libc::c_int; 2]> {
    let mut fds = [-1 as libc::c_int; 2];
    // SAFETY: two ints for pipe2.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return None;
    }
    Some(fds)
}

fn read_byte(fd: libc::c_int) -> Option<u8> {
    let mut b = 0u8;
    loop {
        // SAFETY: one byte into b.
        let n = unsafe { libc::read(fd, &mut b as *mut u8 as *mut libc::c_void, 1) };
        if n == 1 {
            return Some(b);
        }
        if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        return None;
    }
}

fn write_byte(fd: libc::c_int, b: u8) -> bool {
    loop {
        // SAFETY: one byte from b.
        let n = unsafe { libc::write(fd, &b as *const u8 as *const libc::c_void, 1) };
        if n == 1 {
            return true;
        }
        if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        return false;
    }
}

/// Open (`/dev/input/event*`) while this server's console is on view, or
/// close them when switched away so input on other consoles never wakes it.
/// Synchronous: returns only after the devices are opened (and `HELD`
/// refreshed via `EVIOCGKEY`) or closed.
pub fn set_active(on: bool) {
    let Some(ctrl) = CTRL.get() else {
        return;
    };
    let guard = ctrl.lock().unwrap();
    let (ctrl_w, ack_r) = *guard;
    if write_byte(ctrl_w, u8::from(on)) {
        if let Some(held) = read_byte(ack_r) {
            if on {
                HELD.store(held, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }
}

/// Start the input thread, initially open if `active` is true and closed
/// (sleeping on its control pipe) otherwise.
pub fn start(notify: Notify, active: bool) {
    let Some([ctrl_r, ctrl_w]) = pipe_cloexec() else {
        return;
    };
    let Some([ack_r, ack_w]) = pipe_cloexec() else {
        // SAFETY: closing the pipe fds we just opened.
        unsafe {
            libc::close(ctrl_r);
            libc::close(ctrl_w);
        }
        return;
    };
    let _ = CTRL.set(Mutex::new((ctrl_w, ack_r)));
    // SAFETY: ctrl_r and ack_w are newly created pipe fds owned by the thread,
    // so if it ever exits early ack_w closes and set_active() won't block.
    let ctrl_r = unsafe { OwnedFd::from_raw_fd(ctrl_r) };
    let ack_w = unsafe { OwnedFd::from_raw_fd(ack_w) };
    crate::net::spawn(move || {
        let mut files: Vec<File> = Vec::new();
        let mut pfds: Vec<libc::pollfd> = Vec::new();
        // struct input_event on 32-bit Linux: seconds and microseconds
        // (u32 each), type, code (u16), value (i32)
        let mut b = [0u8; 16 * 16];
        loop {
            pfds.clear();
            pfds.push(libc::pollfd {
                fd: ctrl_r.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
            for f in &files {
                pfds.push(libc::pollfd {
                    fd: f.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                });
            }
            // SAFETY: pfds is a valid array of pollfd structs.
            let r = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, -1) };
            if r < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return;
            }
            if pfds[0].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                let Some(cmd) = read_byte(ctrl_r.as_raw_fd()) else {
                    return;
                };
                if cmd != 0 {
                    files.clear();
                    let (opened, held) = open_devices();
                    files = opened;
                    let _ = write_byte(ack_w.as_raw_fd(), held);
                } else {
                    files.clear();
                    let _ = write_byte(ack_w.as_raw_fd(), 0);
                }
                continue;
            }
            let active = crate::glass::ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
            let mut drop_idx = Vec::new();
            for (i, f) in files.iter_mut().enumerate() {
                let rev = pfds[i + 1].revents;
                if rev == 0 {
                    continue;
                }
                if rev & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                    drop_idx.push(i);
                    continue;
                }
                loop {
                    match f.read(&mut b) {
                        Ok(0) => {
                            drop_idx.push(i);
                            break;
                        }
                        Ok(n) => {
                            if active {
                                for ev in b[..n - n % 16].chunks(16) {
                                    let ty = u16::from_le_bytes([ev[8], ev[9]]);
                                    let code = u16::from_le_bytes([ev[10], ev[11]]);
                                    let value =
                                        i32::from_le_bytes([ev[12], ev[13], ev[14], ev[15]]);
                                    notify(Msg::Input(ty, code, value));
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => {
                            drop_idx.push(i);
                            break;
                        }
                    }
                }
            }
            for i in drop_idx.into_iter().rev() {
                files.remove(i);
            }
        }
    });
    if active {
        set_active(true);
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
