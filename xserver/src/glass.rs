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
//! - **The screen is the framebuffer.** The windows draw straight into
//!   the server's screen (`layout`): with two framebuffers (640x480x2 and
//!   320x200, which fit the area twice), that is the one core 1 isn't
//!   showing, and every `FRAME` that something was drawn core 1 is told to
//!   show it from its next frame (`FEATURE_FLIP`), so no frame shows a draw
//!   half done; then the rows drawn are copied to the other one (SRAM to
//!   SRAM), which is drawn in next. 640x480x4 fills the area: the screen is
//!   then the server's own (in PSRAM), and the rows drawn go to the one
//!   framebuffer by DMA with no tear (`RP_GLASS_CHASE`, `FEATURE_COPY`):
//!   core 1 lets the copy write only rows it has read of the frame on its
//!   way, so that frame shows none of the draw and the next all of it. The
//!   copy runs on a thread of its own; until it is done the server handles
//!   input but nothing that can draw (`settle`), so the screen it reads
//!   from holds still. With an older core 1, or `CRYSTALX_NOCHASE`, the
//!   rows are copied by the CPU (which can tear).
//! - **The pointer** is core 1's to draw (`FEATURE_POINTER`): moving it is
//!   a word written, nothing drawn.
//! - **Switched away**, with flips, the windows are copied into their own
//!   pixels before the console lets go (the area becomes text), and back
//!   onto the screen when it is ours again.

use crate::server::Server;
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

const MAP: usize = 0x25940;
const MAGIC: u32 = u32::from_le_bytes(*b"GLAS");
const VERSION: u32 = 4;
const VERSION_OFF: usize = 0x004;
const SIZE_OFF: usize = 0x008;
const OWNER_OFF: usize = 0x020;
const OWNER_FB: u32 = 2;
const FB_FORMAT_OFF: usize = 0x03c;
const FEATURES_OFF: usize = 0x018;
const SHOWN_AT_OFF: usize = 0x01c;
const SHOW_AT_OFF: usize = 0x040;
const POINTER_AT_OFF: usize = 0x044;
const POINTER_OFF: usize = 0x048;
const POINTER_COLOURS_OFF: usize = 0x04c;
const POINTER_ROWS_OFF: usize = 0x25900;
const FEATURE_FLIP: u32 = 1 << 0;
const FEATURE_POINTER: u32 = 1 << 1;
const FEATURE_COPY: u32 = 1 << 2;
/// _IOW('G', 3, struct rp_glass_present)
const RP_GLASS_CHASE: libc::c_ulong = 0x400c_4703;
const FB_MAX: usize = 640 * 480 / 2;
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
    /// Screen rows drawn in since the last show.
    dirty: Vec<bool>,
    /// Core 1 draws the pointer (`FEATURE_POINTER`).
    hw_pointer: bool,
    /// Two framebuffers, flipped between (`FEATURE_FLIP`, and they fit).
    flip: bool,
    /// The framebuffer drawn in, with flips: its offset from `FB`.
    back: usize,
    /// Where the pointer is (its hot spot).
    ptr: (i32, i32),
    last: Instant,
    /// The glassterm the console had, given it back at the end.
    glassterm: Option<i32>,
    /// /dev/glass (None once let go, at the end).
    glass: Option<File>,
    /// Copies by RP_GLASS_CHASE, on their own thread (`FEATURE_COPY`,
    /// one framebuffer).
    chase: Option<Chase>,
}

/// The thread that makes the copies, and whether one is under way.
struct Chase {
    tx: std::sync::mpsc::Sender<[u32; 3]>,
    busy: std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
}

impl Chase {
    /// The thread uses `glass`'s descriptor, not a copy of it: the server
    /// closes /dev/glass before it gives the console back (Glass's drop),
    /// and a copy closed after that would look to the driver like a
    /// server that died, which puts the console back to text under the
    /// glassterm that just took it. Nothing is copied once the server has
    /// settled, so the descriptor isn't used after it is closed.
    fn start(glass: &File) -> Option<Chase> {
        let fd = glass.as_raw_fd();
        let (tx, rx) = std::sync::mpsc::channel::<[u32; 3]>();
        let busy = std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let b = busy.clone();
        crate::net::spawn(move || {
            for p in rx {
                // SAFETY: RP_GLASS_CHASE takes a pointer to its three words;
                // fd is open while copies are sent (see above).
                if unsafe { libc::ioctl(fd, RP_GLASS_CHASE as _, p.as_ptr()) } < 0 {
                    eprintln!(
                        "crystalx: RP_GLASS_CHASE: {}",
                        std::io::Error::last_os_error()
                    );
                }
                let (m, cv) = &*b;
                *m.lock().unwrap() = false;
                cv.notify_all();
            }
        });
        Some(Chase { tx, busy })
    }

    /// Rows `at..at + len` of the screen at `src` to the framebuffer.
    fn copy(&self, src: *const u8, at: usize, len: usize) -> bool {
        *self.busy.0.lock().unwrap() = true;
        if self.tx.send([src as u32, at as u32, len as u32]).is_err() {
            *self.busy.0.lock().unwrap() = false;
            return false;
        }
        true
    }

    fn wait(&self) {
        let (m, cv) = &*self.busy;
        let mut b = m.lock().unwrap();
        while *b {
            b = cv.wait(b).unwrap();
        }
    }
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
    p.to_str()?
        .strip_prefix("/dev/tty")?
        .parse()
        .ok()
        .filter(|&n| n > 0)
}

impl Glass {
    /// The display for console `vt`, the server's screen (a `w` x `h` at
    /// the visual's depth).
    pub fn open(vt: u32, srv: &mut Server) -> Result<Glass, String> {
        let (w, h) = (srv.screen_w, srv.screen_h);
        let depth = crate::visual::get().depth;
        let small = match (w, h) {
            (640, 480) => false,
            (320, 200) => true,
            _ => {
                return Err(format!(
                    "the glass display is 640x480 or 320x200, not {w}x{h}"
                ))
            }
        };
        if depth != 2 && depth != 4 {
            return Err(format!("the glass display has depth 2 or 4, not {depth}"));
        }
        let glass = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/glass")
            .map_err(|e| format!("/dev/glass: {e}"))?;
        // SAFETY: a shared mapping of the display area's Linux part.
        let area = unsafe {
            libc::mmap(
                core::ptr::null_mut(),
                MAP,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                glass.as_raw_fd(),
                0,
            )
        };
        if area == libc::MAP_FAILED {
            return Err(format!(
                "/dev/glass: mmap: {}",
                std::io::Error::last_os_error()
            ));
        }
        let area = area as *mut u32;
        // SAFETY: the mapping's first words.
        let (magic, version) = unsafe {
            (
                area.read_volatile(),
                area.add(VERSION_OFF / 4).read_volatile(),
            )
        };
        if magic != MAGIC || version != VERSION {
            return Err(format!("/dev/glass: version {version}, not {VERSION}"));
        }
        // SAFETY: as above.
        let size = unsafe { area.add(SIZE_OFF / 4).read_volatile() };
        if (size & 0xffff) < 640 || (size >> 16) < if small { 400 } else { 480 } {
            return Err(format!(
                "the display's mode is {}x{}, too small",
                size & 0xffff,
                size >> 16
            ));
        }
        let tty = OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!("/dev/tty{vt}"))
            .map_err(|e| format!("/dev/tty{vt}: {e}"))?;
        let mut kbmode: libc::c_int = 0;
        ioctl(&tty, KDGKBMODE, &mut kbmode as *mut _ as libc::c_ulong)
            .map_err(|e| format!("KDGKBMODE: {e}"))?;
        // a glassterm on the console lets go of the display as for a switch
        // away (SIGUSR1); it has it back, and the switches, when this ends
        let glassterm = glassterm_on(vt).map(|(pid, _)| pid);
        if let Some(pid) = glassterm {
            glassterm_off(vt, pid);
        }
        let mode = VtMode {
            mode: VT_PROCESS,
            waitv: 0,
            relsig: libc::SIGUSR1 as i16,
            acqsig: libc::SIGUSR2 as i16,
            frsig: 0,
        };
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
        // SAFETY: as above.
        let features = unsafe { area.add(FEATURES_OFF / 4).read_volatile() };
        let hw_pointer = features & FEATURE_POINTER != 0;
        if !hw_pointer {
            eprintln!("crystalx: the display's core 1 draws no pointer (an older boot stub)");
        }
        let bytes = (w * depth as i32 / 8 * h) as usize;
        let flip = features & FEATURE_FLIP != 0
            && 2 * bytes <= FB_MAX
            && std::env::var_os("CRYSTALX_NOFLIP").is_none();
        let chase = (!flip
            && !small
            && features & FEATURE_COPY != 0
            && std::env::var_os("CRYSTALX_NOCHASE").is_none())
        .then(|| Chase::start(&glass))
        .flatten();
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
            dirty: vec![false; h as usize],
            hw_pointer,
            flip,
            back: 0,
            ptr: (w / 2, h / 2),
            last: Instant::now() - FRAME,
            glassterm,
            glass: Some(glass),
            chase,
        };
        ioctl(&g.tty, KDSETMODE, KD_GRAPHICS).map_err(|e| format!("KDSETMODE: {e}"))?;
        ioctl(&g.tty, KDSKBMODE, K_OFF).map_err(|e| format!("KDSKBMODE: {e}"))?;
        let mut st = VtStat::default();
        if ioctl(&g.tty, VT_GETSTATE, &mut st as *mut _ as libc::c_ulong).is_ok()
            && u32::from(st.active) == vt
        {
            g.take(srv);
        } else {
            g.away(srv);
            crate::net::hold(true);
        }
        Ok(g)
    }

    fn wr(&self, off: usize, v: u32) {
        // SAFETY: within the mapping (MAP bytes), word aligned.
        unsafe { self.area.add(off / 4).write_volatile(v) }
    }

    fn rd(&self, off: usize) -> u32 {
        // SAFETY: within the mapping (MAP bytes), word aligned.
        unsafe { self.area.add(off / 4).read_volatile() }
    }

    /// Bytes in a framebuffer.
    fn bytes(&self) -> usize {
        (self.w * self.depth as i32 / 8 * self.h) as usize
    }

    /// Bytes in a row.
    fn stride(&self) -> usize {
        (self.w * self.depth as i32 / 8) as usize
    }

    fn fb(&self, at: usize) -> *mut u8 {
        // SAFETY: both framebuffers are inside the mapping (`FB_MAX`).
        unsafe { (self.area as *mut u8).add(FB + at) }
    }

    /// The framebuffer shown, with flips (the one not drawn in).
    fn front(&self) -> usize {
        if self.back == 0 {
            self.bytes()
        } else {
            0
        }
    }

    /// With flips, the server's screen made the back framebuffer.
    fn bind(&self, srv: &Server) {
        if !self.flip {
            return;
        }
        let n = (self.w * self.h) as usize;
        // SAFETY: the back framebuffer, inside the mapping, which lasts as
        // long as the server (the screen is let go of in `away` and `drop`
        // before it is unmapped); only the server's one thread touches it.
        let v = unsafe { crate::raster::Mem::raw(self.fb(self.back), self.bytes()) };
        srv.screen.borrow_mut().d = crate::raster::Buf::Packed {
            bits: self.depth,
            n,
            v,
        };
    }

    /// The pointer's picture and colours for core 1 (`ARROW`: '#' colour
    /// 1, black; '.' colour 2, white), then where it is, shown.
    fn pointer_on(&self, rgb565: impl Fn(u32) -> u32) {
        let vis = crate::visual::get();
        for (i, line) in ARROW.iter().enumerate() {
            let mut bits = 0u32;
            for (x, &c) in line.iter().enumerate() {
                let v = match c {
                    b'#' => 1,
                    b'.' => 2,
                    _ => 0,
                };
                bits |= v << (30 - 2 * x);
            }
            self.wr(POINTER_ROWS_OFF + 4 * i, bits);
        }
        self.wr(
            POINTER_COLOURS_OFF,
            rgb565(vis.black()) | rgb565(vis.white()) << 16,
        );
        self.pointer_at();
        self.wr(POINTER_OFF, 1);
    }

    fn pointer_at(&self) {
        let (x, y) = self.ptr;
        self.wr(POINTER_AT_OFF, x as u16 as u32 | (y as u16 as u32) << 16);
    }

    /// The display ours: the palette, the format, the framebuffers, the
    /// pointer, then the owner word; the screen shown again.
    fn take(&mut self, srv: &mut Server) {
        let vis = crate::visual::get();
        let c = |k: u32| {
            let rgb = vis.palette.get(k as usize).copied().unwrap_or(0);
            let (r, g, b) = (rgb >> 16 & 0xff, rgb >> 8 & 0xff, rgb & 0xff);
            (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
        };
        for i in 0..8u32 {
            self.wr(PALETTE_OFF + 4 * i as usize, c(2 * i) | c(2 * i + 1) << 16);
        }
        self.wr(FB_FORMAT_OFF, self.format);
        // the first framebuffer shown, black (the area holds the console's
        // text, which as pixels is garbage) until the first draw
        self.wr(SHOW_AT_OFF, 0);
        // SAFETY: the first framebuffer, inside the mapping.
        unsafe { std::ptr::write_bytes(self.fb(0), 0, self.bytes()) };
        if self.flip {
            // drawn in the other, shown at the first draw
            self.back = self.bytes();
            self.bind(srv);
            srv.screen_on = true;
            srv.refresh();
        }
        if self.hw_pointer {
            self.pointer_on(c);
        }
        std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
        self.wr(OWNER_OFF, OWNER_FB);
        self.active = true;
        ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        self.dirty.fill(true);
        self.last = Instant::now() - FRAME;
    }

    /// The display not ours: with flips, the windows kept in their own
    /// pixels (the framebuffers become the console's text).
    fn away(&mut self, srv: &mut Server) {
        if self.flip {
            srv.screen_on = false;
            srv.refresh();
            // nothing on the screen to draw in: the server's own again
            let mut scr = srv.screen.borrow_mut();
            let (pw, ph, depth) = (scr.pw, scr.ph, scr.depth);
            scr.d = crate::raster::Buf::new(depth, (pw * ph) as usize);
        }
        self.dirty.fill(false);
    }

    /// Switched away from: stop drawing, let the console go, close input
    /// devices, and hold the clients (an X session not on view sleeps, and
    /// can be swapped out).
    pub fn release(&mut self, srv: &mut Server) {
        // no copy left to land in the console's text
        self.settle();
        self.active = false;
        ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::input::set_active(false);
        self.away(srv);
        crate::net::hold(true);
        let _ = ioctl(&self.tty, VT_RELDISP, 1);
    }

    /// Switched back to: the display again, all of it drawn, input devices
    /// reopened, the clients going on.
    pub fn acquire(&mut self, srv: &mut Server) {
        let _ = ioctl(&self.tty, VT_RELDISP, VT_ACKACQ);
        self.take(srv);
        crate::input::set_active(true);
        crate::net::hold(false);
    }

    /// A copy to the framebuffer under way done: before anything that can
    /// draw on the screen it reads from.
    pub fn settle(&self) {
        if let Some(c) = &self.chase {
            c.wait();
        }
    }

    /// Show console `n` (Alt-Fn).
    pub fn switch_to(&self, n: u32) {
        if n != self.vt {
            let _ = ioctl(&self.tty, VT_ACTIVATE, n as libc::c_ulong);
        }
    }

    /// The rows drawn in since the last call (`Server::dirty_rows`).
    pub fn note(&mut self, srv: &Server) {
        for &(a, b) in &srv.dirty_rows {
            let (a, b) = (a.max(0), b.min(self.h));
            if a < b {
                self.dirty[a as usize..b as usize].fill(true);
            }
        }
    }

    /// The pointer moved: core 1 draws it there.
    pub fn pointer(&mut self, x: i32, y: i32) {
        self.ptr = (x, y);
        if self.active && self.hw_pointer {
            self.pointer_at();
        }
    }

    /// How long until a draw is due, if one is waiting.
    pub fn due(&self) -> Option<Duration> {
        (self.active && self.dirty.iter().any(|&d| d))
            .then(|| FRAME.saturating_sub(self.last.elapsed()))
    }

    /// What was drawn shown, if it's time: with flips, the back
    /// framebuffer flipped to, then its new rows copied to the other,
    /// which becomes the back one; else the new rows copied to the one.
    pub fn draw(&mut self, srv: &mut Server) {
        if self.due() != Some(Duration::ZERO) {
            return;
        }
        self.last = Instant::now();
        let mut runs: Vec<(i32, i32)> = Vec::new();
        for y in 0..self.h {
            if !std::mem::take(&mut self.dirty[y as usize]) {
                continue;
            }
            match runs.last_mut() {
                Some(r) if r.1 == y => r.1 = y + 1,
                _ => runs.push((y, y + 1)),
            }
        }
        let row = self.stride();
        if !self.flip {
            let scr = srv.screen.borrow();
            let crate::raster::Buf::Packed { v, .. } = &scr.d else {
                return;
            };
            // one copy from the first row drawn to the last, so that they
            // show in one frame
            if let (Some(c), Some(&(a, _)), Some(&(_, b))) =
                (&self.chase, runs.first(), runs.last())
            {
                let (at, len) = (a as usize * row, (b - a) as usize * row);
                let src = v[at..at + len].as_ptr();
                self.settle();
                if (src as usize).is_multiple_of(4) && c.copy(src, at, len) {
                    return;
                }
            }
            for (a, b) in runs {
                let (at, len) = (a as usize * row, (b - a) as usize * row);
                // SAFETY: rows a..b of the framebuffer, inside the mapping.
                unsafe {
                    std::ptr::copy_nonoverlapping(v[at..at + len].as_ptr(), self.fb(at), len)
                };
            }
            return;
        }
        // shown from core 1's next frame; once it is, the rows to the other
        std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
        self.wr(SHOW_AT_OFF, self.back as u32);
        let t0 = Instant::now();
        while self.rd(SHOWN_AT_OFF) as usize != self.back
            && t0.elapsed() < Duration::from_millis(50)
        {
            std::thread::sleep(Duration::from_millis(1));
        }
        let (from, to) = (self.back, self.front());
        for (a, b) in runs {
            let (at, len) = (a as usize * row, (b - a) as usize * row);
            // SAFETY: rows a..b of each framebuffer, which don't overlap.
            unsafe { std::ptr::copy_nonoverlapping(self.fb(from + at), self.fb(to + at), len) };
        }
        self.back = to;
        self.bind(srv);
    }
}

impl Drop for Glass {
    /// The console back as it was: text, its keyboard, its own switching
    /// (the console driver puts its text back on the display); and to its
    /// glassterm, if it had one (SIGUSR2, as for a switch back: it takes
    /// the switches again and draws if the console is on view).
    fn drop(&mut self) {
        self.settle();
        crate::input::set_active(false);
        // no more copies: the thread ends, and never uses the descriptor again
        self.chase = None;
        let mode = VtMode {
            mode: VT_AUTO,
            waitv: 0,
            relsig: 0,
            acqsig: 0,
            frsig: 0,
        };
        let _ = ioctl(&self.tty, VT_SETMODE, &mode as *const _ as libc::c_ulong);
        let _ = ioctl(&self.tty, KDSKBMODE, self.kbmode as libc::c_ulong);
        let _ = ioctl(&self.tty, KDSETMODE, KD_TEXT);
        // /dev/glass let go of (the mapping and the file) before glassterm
        // takes the console back: its last close puts a console the server
        // claimed back to text if it is in graphics mode (for a server that
        // died), which would undo glassterm's taking it (its graphics mode
        // and its switches) were this file still open then
        // SAFETY: the mapping made in `open`; nothing uses it after this.
        unsafe { libc::munmap(self.area as *mut libc::c_void, MAP) };
        self.glass = None;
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
        for s in [
            libc::SIGUSR1,
            libc::SIGUSR2,
            libc::SIGTERM,
            libc::SIGINT,
            libc::SIGHUP,
        ] {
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
        } else if n < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
        {
            return;
        }
    });
}
