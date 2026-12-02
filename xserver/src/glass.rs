// SPDX-License-Identifier: MIT
//! The glass display: the framebuffer through /dev/glass
//! (linux/drivers/rp2350/rp2350-glass.h), and the Linux console it
//! belongs to.
//!
//! - **One console, one server.** The server takes its console into
//!   graphics mode (KDSETMODE), turns its keyboard off as text (KDSKBMODE
//!   K_OFF: keys come from the input devices, `input`) and asks to be told
//!   about switches (VT_SETMODE VT_PROCESS). While its console is on view
//!   it has the display: the framebuffer's format, the palette and the
//!   owner word, then the pixels. Switched away from, it lets go and stops
//!   drawing; switched back to, it takes the display and draws it all.
//! - **Damage** is kept by bands of `BAND` rows: a band some window drew in
//!   is composed again (`screen::rows_raw`, palette entries), the pointer's
//!   arrow put over it, and the band packed into the framebuffer, at most
//!   every `FRAME`.

use crate::server::Server;
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

const MAP: usize = 0x25900;
const MAGIC: u32 = u32::from_le_bytes(*b"GLAS");
const VERSION: u32 = 4;
const VERSION_OFF: usize = 0x004;
const SIZE_OFF: usize = 0x008;
const OWNER_OFF: usize = 0x020;
const OWNER_FB: u32 = 2;
const FB_FORMAT_OFF: usize = 0x03c;
const PALETTE_OFF: usize = 0x0a0;
const FB: usize = 0x100;

// linux/kd.h, linux/vt.h
const KDSETMODE: libc::c_ulong = 0x4b3a;
const KD_TEXT: libc::c_ulong = 0;
const KD_GRAPHICS: libc::c_ulong = 1;
const KDGKBMODE: libc::c_ulong = 0x4b44;
const KDSKBMODE: libc::c_ulong = 0x4b45;
const K_OFF: libc::c_ulong = 4;
const VT_SETMODE: libc::c_ulong = 0x5602;
const VT_GETSTATE: libc::c_ulong = 0x5603;
const VT_RELDISP: libc::c_ulong = 0x5605;
const VT_ACTIVATE: libc::c_ulong = 0x5606;
const VT_AUTO: i8 = 0;
const VT_PROCESS: i8 = 1;
const VT_ACKACQ: libc::c_ulong = 2;

#[repr(C)]
struct VtMode {
    mode: i8,
    waitv: i8,
    relsig: i16,
    acqsig: i16,
    frsig: i16,
}

#[repr(C)]
#[derive(Default)]
struct VtStat {
    active: u16,
    signal: u16,
    state: u16,
}

/// Rows composed at a time.
const BAND: i32 = 16;
/// The least time between two draws.
const FRAME: Duration = Duration::from_millis(50);

/// The pointer: an arrow, '#' black and '.' white, its point the hot spot.
const ARROW: [&[u8; 11]; 16] = [
    b"#          ",
    b"##         ",
    b"#.#        ",
    b"#..#       ",
    b"#...#      ",
    b"#....#     ",
    b"#.....#    ",
    b"#......#   ",
    b"#.......#  ",
    b"#........# ",
    b"#.....#####",
    b"#..#..#    ",
    b"#.# #..#   ",
    b"##  #..#   ",
    b"#    #..#  ",
    b"     ####  ",
];

/// The display is the server's (for the input threads: keys typed on
/// another console are dropped there, without waking the server).
pub static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct Glass {
    area: *mut u32,
    tty: File,
    vt: u32,
    kbmode: libc::c_int,
    /// The console is on view and the display ours.
    pub active: bool,
    format: u32,
    w: i32,
    h: i32,
    depth: u8,
    dirty: Vec<bool>,
    /// Where the arrow is (its hot spot).
    ptr: (i32, i32),
    last: Instant,
    rows: Vec<u32>,
    /// Whether the kernel copies rows for us (RP_GLASS_PRESENT, DMA);
    /// false once it says it can't.
    dma: bool,
    /// The glassterm the console had, given it back at the end.
    glassterm: Option<i32>,
    _glass: File,
}

fn ioctl(fd: &File, req: libc::c_ulong, arg: libc::c_ulong) -> std::io::Result<libc::c_int> {
    // SAFETY: the requests used here take an int or a pointer to their
    // struct, which the callers pass.
    let r = unsafe { libc::ioctl(fd.as_raw_fd(), req as _, arg) };
    if r < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(r)
    }
}

/// The glassterm on console `vt`, if one is running there: its
/// /run/glassterm.N says "PID PTY on|off" (extras/glassterm), off once it
/// has let go of the display.
fn glassterm_on(vt: u32) -> Option<(i32, bool)> {
    let s = std::fs::read_to_string(format!("/run/glassterm.{vt}")).ok()?;
    let mut f = s.split_whitespace();
    let pid: i32 = f.next()?.parse().ok()?;
    let off = f.nth(1) == Some("off");
    // SAFETY: signal 0 only asks whether pid is there.
    (pid > 0 && unsafe { libc::kill(pid, 0) } == 0).then_some((pid, off))
}

/// A glassterm told to let go (SIGUSR1): until it says it has (its mark
/// says off), at most a second.
fn glassterm_off(vt: u32, pid: i32) {
    // SAFETY: a signal to the glassterm process.
    unsafe { libc::kill(pid, libc::SIGUSR1) };
    for _ in 0..100 {
        if glassterm_on(vt).is_none_or(|(p, off)| p != pid || off) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// The console stdin is, as its number (/dev/ttyN).
pub fn stdin_vt() -> Option<u32> {
    let p = std::fs::read_link("/proc/self/fd/0").ok()?;
    p.to_str()?.strip_prefix("/dev/tty")?.parse().ok().filter(|&n| n > 0)
}

impl Glass {
    /// The display for console `vt`, a `w` x `h` screen at the visual's depth.
    pub fn open(vt: u32, w: i32, h: i32) -> Result<Glass, String> {
        let depth = crate::visual::get().depth;
        let small = match (w, h) {
            (640, 480) => false,
            (320, 200) => true,
            _ => return Err(format!("the glass display is 640x480 or 320x200, not {w}x{h}")),
        };
        if depth != 2 && depth != 4 {
            return Err(format!("the glass display has depth 2 or 4, not {depth}"));
        }
        let glass = OpenOptions::new().read(true).write(true).open("/dev/glass").map_err(|e| format!("/dev/glass: {e}"))?;
        // SAFETY: a shared mapping of the display area's Linux part.
        let area = unsafe {
            libc::mmap(core::ptr::null_mut(), MAP, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, glass.as_raw_fd(), 0)
        };
        if area == libc::MAP_FAILED {
            return Err(format!("/dev/glass: mmap: {}", std::io::Error::last_os_error()));
        }
        let area = area as *mut u32;
        // SAFETY: the mapping's first words.
        let (magic, version) = unsafe { (area.read_volatile(), area.add(VERSION_OFF / 4).read_volatile()) };
        if magic != MAGIC || version != VERSION {
            return Err(format!("/dev/glass: version {version}, not {VERSION}"));
        }
        // SAFETY: as above.
        let size = unsafe { area.add(SIZE_OFF / 4).read_volatile() };
        if (size & 0xffff) < 640 || (size >> 16) < if small { 400 } else { 480 } {
            return Err(format!("the display's mode is {}x{}, too small", size & 0xffff, size >> 16));
        }
        let tty = OpenOptions::new().read(true).write(true).open(format!("/dev/tty{vt}")).map_err(|e| format!("/dev/tty{vt}: {e}"))?;
        let mut kbmode: libc::c_int = 0;
        ioctl(&tty, KDGKBMODE, &mut kbmode as *mut _ as libc::c_ulong).map_err(|e| format!("KDGKBMODE: {e}"))?;
        // a glassterm on the console lets go of the display as for a switch
        // away (SIGUSR1); it has it back, and the switches, when this ends
        let glassterm = glassterm_on(vt).map(|(pid, _)| pid);
        if let Some(pid) = glassterm {
            glassterm_off(vt, pid);
        }
        let mode = VtMode { mode: VT_PROCESS, waitv: 0, relsig: libc::SIGUSR1 as i16, acqsig: libc::SIGUSR2 as i16, frsig: 0 };
        ioctl(&tty, VT_SETMODE, &mode as *const _ as libc::c_ulong).map_err(|e| {
            // the console glassterm's again
            if let Some(pid) = glassterm {
                // SAFETY: a signal to the glassterm process.
                unsafe { libc::kill(pid, libc::SIGUSR2) };
            }
            format!("VT_SETMODE: {e}")
        })?;
        // the console ours: put back as text by the driver should this
        // end without doing it (RP_GLASS_CLAIM, _IOW('G', 2, int))
        let _ = ioctl(&glass, 0x4004_4702, vt as libc::c_ulong);
        let mut g = Glass {
            area,
            tty,
            vt,
            kbmode,
            active: false,
            format: depth as u32 | (small as u32) << 8,
            w,
            h,
            depth,
            dirty: vec![false; ((h + BAND - 1) / BAND) as usize],
            ptr: (w / 2, h / 2),
            last: Instant::now() - FRAME,
            rows: vec![0; (w * BAND) as usize],
            glassterm,
            // off: the kernel's DMA keeps the display in sync (it reads
            // through the XIP stream) but is slower than the scan by less
            // than it needs, and the server waits for it; the CPU's copy
            // was better (README.md, "DMA presents"). CRYSTALX_DMA=1 tries it
            dma: std::env::var_os("CRYSTALX_DMA").is_some_and(|v| v == "1"),
            _glass: glass,
        };
        ioctl(&g.tty, KDSETMODE, KD_GRAPHICS).map_err(|e| format!("KDSETMODE: {e}"))?;
        ioctl(&g.tty, KDSKBMODE, K_OFF).map_err(|e| format!("KDSKBMODE: {e}"))?;
        let mut st = VtStat::default();
        if ioctl(&g.tty, VT_GETSTATE, &mut st as *mut _ as libc::c_ulong).is_ok() && u32::from(st.active) == vt {
            g.take();
        } else {
            crate::net::hold(true);
        }
        Ok(g)
    }

    fn wr(&self, off: usize, v: u32) {
        // SAFETY: within the mapping (MAP bytes), word aligned.
        unsafe { self.area.add(off / 4).write_volatile(v) }
    }

    /// The display ours: the palette, the format, then the owner word; all
    /// of it to draw.
    fn take(&mut self) {
        let vis = crate::visual::get();
        for i in 0..8 {
            let c = |k: usize| {
                let rgb = vis.palette.get(k).copied().unwrap_or(0);
                let (r, g, b) = (rgb >> 16 & 0xff, rgb >> 8 & 0xff, rgb & 0xff);
                (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
            };
            self.wr(PALETTE_OFF + 4 * i, c(2 * i) | c(2 * i + 1) << 16);
        }
        self.wr(FB_FORMAT_OFF, self.format);
        // black until the first draw: the area still holds the console's
        // grid, font and pairs, which as pixels are garbage
        let len = (self.w * self.depth as i32 / 8 * self.h) as usize;
        // SAFETY: the framebuffer, inside the mapping.
        unsafe { std::ptr::write_bytes(self.fb_ptr(), 0, len) };
        std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
        self.wr(OWNER_OFF, OWNER_FB);
        self.active = true;
        ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        self.dirty.fill(true);
    }

    /// Switched away from: stop drawing, let the console go, and hold the
    /// clients (an X session not on view sleeps, and can be swapped out).
    pub fn release(&mut self) {
        self.active = false;
        ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::net::hold(true);
        let _ = ioctl(&self.tty, VT_RELDISP, 1);
    }

    /// Switched back to: the display again, all of it drawn, the clients
    /// going on.
    pub fn acquire(&mut self) {
        let _ = ioctl(&self.tty, VT_RELDISP, VT_ACKACQ);
        self.take();
        crate::net::hold(false);
    }

    /// Show console `n` (Alt-Fn).
    pub fn switch_to(&self, n: u32) {
        if n != self.vt {
            let _ = ioctl(&self.tty, VT_ACTIVATE, n as libc::c_ulong);
        }
    }

    fn rows_dirty(&mut self, y0: i32, y1: i32) {
        let (a, b) = (y0.max(0) / BAND, (y1.min(self.h) - 1) / BAND);
        for i in a..=b {
            if let Some(d) = self.dirty.get_mut(i as usize) {
                *d = true;
            }
        }
    }

    /// What changed since the last call: windows drawn in (`srv.dirty`),
    /// or everything (`all`: windows shown, moved or gone).
    pub fn note(&mut self, srv: &Server, all: bool) {
        if all {
            self.dirty.fill(true);
            return;
        }
        for &top in &srv.dirty {
            if let Some(w) = srv.wins.get(&top) {
                self.rows_dirty(w.y, w.y + w.h + 2 * w.bw);
            }
        }
    }

    /// The pointer moved.
    pub fn pointer(&mut self, x: i32, y: i32) {
        if (x, y) == self.ptr {
            return;
        }
        let oy = self.ptr.1;
        self.rows_dirty(oy, oy + ARROW.len() as i32);
        self.rows_dirty(y, y + ARROW.len() as i32);
        self.ptr = (x, y);
    }

    /// How long until a draw is due, if one is waiting.
    pub fn due(&self) -> Option<Duration> {
        (self.active && self.dirty.iter().any(|&d| d)).then(|| FRAME.saturating_sub(self.last.elapsed()))
    }

    /// The damaged bands into the framebuffer, if it's time.
    pub fn draw(&mut self, srv: &Server) {
        if self.due() != Some(Duration::ZERO) {
            return;
        }
        self.last = Instant::now();
        let vis = crate::visual::get();
        let (white, black) = (vis.white(), vis.black());
        if self.depth == 4 && self.present_sole(srv, white, black) {
            return;
        }
        let stride = (self.w * self.depth as i32 / 8) as usize;
        let mut all_rows = std::mem::take(&mut self.rows);
        for band in 0..self.dirty.len() {
            if !std::mem::take(&mut self.dirty[band]) {
                continue;
            }
            let y0 = band as i32 * BAND;
            let n = BAND.min(self.h - y0);
            if self.depth == 4 && self.band_packed(srv, y0, n, white, black) {
                continue;
            }
            let rows = &mut all_rows[..(self.w * n) as usize];
            crate::screen::rows_raw(srv, y0, rows);
            // the arrow over it
            let (px, py) = self.ptr;
            for (ay, line) in ARROW.iter().enumerate() {
                let y = py + ay as i32 - y0;
                if !(0..n).contains(&y) {
                    continue;
                }
                for (ax, &c) in line.iter().enumerate() {
                    let x = px + ax as i32;
                    if c != b' ' && (0..self.w).contains(&x) {
                        rows[(y * self.w + x) as usize] = if c == b'#' { black } else { white };
                    }
                }
            }
            // packed, a byte's leftmost pixel in its top bits, a word's
            // bytes in memory order (the width is a multiple of 16)
            for r in 0..n as usize {
                let src = &rows[r * self.w as usize..(r + 1) * self.w as usize];
                let at = FB + (y0 as usize + r) * stride;
                if self.depth == 4 {
                    for (k, p) in src.chunks_exact(8).enumerate() {
                        let b = |i: usize| (p[i] & 15) << 4 | (p[i + 1] & 15);
                        self.wr(at + 4 * k, b(0) | b(2) << 8 | b(4) << 16 | b(6) << 24);
                    }
                } else {
                    for (k, p) in src.chunks_exact(16).enumerate() {
                        let b = |i: usize| (p[i] & 3) << 6 | (p[i + 1] & 3) << 4 | (p[i + 2] & 3) << 2 | (p[i + 3] & 3);
                        self.wr(at + 4 * k, b(0) | b(4) << 8 | b(8) << 16 | b(12) << 24);
                    }
                }
            }
        }
        self.rows = all_rows;
    }
}

impl Glass {
    fn fb_ptr(&self) -> *mut u8 {
        // SAFETY: FB is inside the mapping.
        unsafe { (self.area as *mut u8).add(FB) }
    }

    /// The damaged rows, when one window is the whole screen: runs of them
    /// copied by DMA (the kernel's RP_GLASS_PRESENT: no CPU, and ahead of
    /// the scan), the arrow's rows by the CPU with the arrow over them so
    /// that it never goes missing; false if it isn't one window's.
    fn present_sole(&mut self, srv: &Server, white: u32, black: u32) -> bool {
        let Some((id, pix)) = crate::screen::sole_window(srv, 0, self.h) else { return false };
        let wy = srv.wins[&id].y;
        let (ay0, ay1) = (self.ptr.1.max(0), (self.ptr.1 + ARROW.len() as i32).min(self.h));
        // the damaged rows, as runs
        let mut runs: Vec<(i32, i32)> = Vec::new();
        for band in 0..self.dirty.len() {
            if !std::mem::take(&mut self.dirty[band]) {
                continue;
            }
            let (y0, y1) = (band as i32 * BAND, ((band as i32 + 1) * BAND).min(self.h));
            match runs.last_mut() {
                Some(r) if r.1 == y0 => r.1 = y1,
                _ => runs.push((y0, y1)),
            }
        }
        let row = (self.w / 2) as usize;
        let src = {
            let p = pix.borrow();
            let crate::raster::Buf::Packed { v, .. } = &p.d else { return false };
            v.as_ptr() as usize
        };
        for (y0, y1) in runs {
            // above the arrow, the arrow's, below it
            let pieces = [(y0, y1.min(ay0)), (y0.max(ay0), y1.min(ay1)), (y0.max(ay1), y1)];
            for (k, &(a, b)) in pieces.iter().enumerate() {
                if a >= b {
                    continue;
                }
                let at = (a - wy) as usize * row;
                let len = (b - a) as usize * row;
                if k != 1 && self.dma && self.present(src + at, a as usize * row, len) {
                    continue;
                }
                self.rows_from(&pix, wy, a, b);
                if k == 1 {
                    self.arrow_over(a, b - a, white, black);
                }
            }
        }
        true
    }

    /// len bytes at src (ours) to the framebuffer at off, by the kernel's
    /// DMA; false if it didn't.
    fn present(&mut self, src: usize, off: usize, len: usize) -> bool {
        #[repr(C)]
        struct Present {
            src: u32,
            off: u32,
            len: u32,
        }
        // _IOW('G', 1, struct rp_glass_present)
        const RP_GLASS_PRESENT: libc::c_ulong = 0x400c_4701;
        let p = Present { src: src as u32, off: off as u32, len: len as u32 };
        match ioctl(&self._glass, RP_GLASS_PRESENT, &p as *const _ as libc::c_ulong) {
            Ok(_) => true,
            Err(e) => {
                // a kernel without it: no more tries; anything else (a
                // signal, a switch under way) this once
                if matches!(e.raw_os_error(), Some(libc::ENOTTY) | Some(libc::EINVAL)) {
                    eprintln!("crystalx: no DMA copies ({e}): the CPU copies the framebuffer");
                    self.dma = false;
                }
                false
            }
        }
    }

    /// The arrow over framebuffer rows y0..y0+n.
    fn arrow_over(&self, y0: i32, n: i32, white: u32, black: u32) {
        let row = (self.w / 2) as usize;
        let fb = self.fb_ptr();
        let (px, py) = self.ptr;
        for (ay, line) in ARROW.iter().enumerate() {
            let y = py + ay as i32;
            if !(y0..y0 + n).contains(&y) {
                continue;
            }
            for (ax, &c) in line.iter().enumerate() {
                let x = px + ax as i32;
                if c != b' ' && (0..self.w).contains(&x) {
                    let v = (if c == b'#' { black } else { white } & 15) as u8;
                    // SAFETY: inside the framebuffer.
                    let b = unsafe { &mut *fb.add(y as usize * row + (x / 2) as usize) };
                    *b = if x & 1 == 0 { (*b & 0x0f) | v << 4 } else { (*b & 0xf0) | v };
                }
            }
        }
    }

    /// Band y0 (n rows) at depth 4, straight from the one window's pixels
    /// there (the server's copy of them is the back buffer: drawing in it
    /// isn't seen until here), then the arrow over it; false if it isn't
    /// one window's (`screen::sole_window`).
    fn band_packed(&mut self, srv: &Server, y0: i32, n: i32, white: u32, black: u32) -> bool {
        let Some((id, pix)) = crate::screen::sole_window(srv, y0, n) else { return false };
        let wy = srv.wins[&id].y;
        self.rows_from(&pix, wy, y0, y0 + n);
        self.arrow_over(y0, n, white, black);
        true
    }

    /// Framebuffer rows a..b from the pixels of a window at row wy that
    /// covers them (`screen::sole_window`), by the CPU.
    fn rows_from(&self, pix: &crate::raster::PixRef, wy: i32, a: i32, b: i32) {
        let row = (self.w / 2) as usize;
        let p = pix.borrow();
        let crate::raster::Buf::Packed { v, .. } = &p.d else { return };
        let (s, len) = ((a - wy) as usize * row, (b - a) as usize * row);
        let Some(src) = v.get(s..s + len) else { return };
        // SAFETY: rows a..b of the framebuffer, inside the mapping.
        unsafe { std::ptr::copy_nonoverlapping(src.as_ptr(), self.fb_ptr().add(a as usize * row), len) };
    }
}

impl Drop for Glass {
    /// The console back as it was: text, its keyboard, its own switching
    /// (the console driver puts its text back on the display); and to its
    /// glassterm, if it had one (SIGUSR2, as for a switch back: it takes
    /// the switches again and draws if the console is on view).
    fn drop(&mut self) {
        let mode = VtMode { mode: VT_AUTO, waitv: 0, relsig: 0, acqsig: 0, frsig: 0 };
        let _ = ioctl(&self.tty, VT_SETMODE, &mode as *const _ as libc::c_ulong);
        let _ = ioctl(&self.tty, KDSKBMODE, self.kbmode as libc::c_ulong);
        let _ = ioctl(&self.tty, KDSETMODE, KD_TEXT);
        if let Some(pid) = self.glassterm {
            // SAFETY: a signal to the glassterm process.
            unsafe { libc::kill(pid, libc::SIGUSR2) };
        }
    }
}

/// The signals the server acts on, as messages: the console's switches
/// (SIGUSR1 away, SIGUSR2 back) and the ones that end it. A handler writes
/// the signal's number to a pipe, which a thread reads.
pub fn signals(notify: crate::net::Notify) {
    static mut PIPE_W: libc::c_int = -1;
    extern "C" fn on_signal(sig: libc::c_int) {
        let b = sig as u8;
        // SAFETY: write is async-signal-safe; PIPE_W is set before the handlers.
        unsafe { libc::write(PIPE_W, &b as *const u8 as *const libc::c_void, 1) };
    }
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: two ints for pipe; the handlers installed after PIPE_W is set.
    unsafe {
        if libc::pipe(fds.as_mut_ptr()) != 0 {
            return;
        }
        PIPE_W = fds[1];
        for s in [libc::SIGUSR1, libc::SIGUSR2, libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            let mut sa: libc::sigaction = core::mem::zeroed();
            sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigaction(s, &sa, core::ptr::null_mut());
        }
    }
    let r = fds[0];
    crate::net::spawn(move || loop {
        let mut b = 0u8;
        // SAFETY: one byte into b.
        let n = unsafe { libc::read(r, &mut b as *mut u8 as *mut libc::c_void, 1) };
        if n == 1 {
            notify(crate::net::Msg::Signal(b as i32));
        } else if n < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return;
        }
    });
}
