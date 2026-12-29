// SPDX-License-Identifier: MIT
//! glassbrot - a Mandelbrot explorer for the board's HDMI display, 320x200
//! in 256 colours. README.md says how it is fast; kernel.rs has the inner
//! loops, which asm.rs assembles at start-up.
//!
//! The picture is made in the framebuffer on view, in passes: every 8th
//! pixel each way as 8x8 squares, then the ones half way between, down to
//! single pixels. A bitmap in SRAM has the pixels already known, so a
//! render can be stopped at any pixel and go on later, and a pan or a zoom
//! by 2 keeps every pixel that is on the new picture's grid too.

mod asm;
mod kernel;

use kernel::*;
use std::io::Write;

const W: i32 = 320;
const H: i32 = 200;
const BYTES: usize = 64000;
const ROW: usize = 40; // bytes of known bits a row
const MAX_ZOOM: i32 = 46;
const DEAD: i32 = 8000; // the pad's stick near its middle
const MAX_BLOCKS: i32 = 1 << 14; // of 8 iterations

extern "C" {
    fn sc_open(without: i32) -> i32;
    fn sc_close();
    fn sc_front() -> *mut u8;
    fn sc_back() -> *mut u8;
    fn sc_spare() -> *mut u8;
    fn sc_stop() -> *mut i32;
    fn sc_go();
    fn sc_flip();
    fn sc_lost() -> i32;
    fn sc_palette(rgb: *const u8);
    fn sc_event(t: *mut i32, c: *mut i32, v: *mut i32) -> i32;
    fn sc_pad(state: *mut i32) -> i32;
    fn sc_pointer(x: i32, y: i32, show: i32);
    fn sc_now_us() -> u32;
    fn sc_slice(us: i32);
    fn sc_wait(ms: i32);
    fn malloc(n: usize) -> *mut u8;
    fn memcpy(to: *mut u8, from: *const u8, n: usize) -> *mut u8;
    fn memset(to: *mut u8, c: i32, n: usize) -> *mut u8;
}

type Code = extern "C" fn(*mut i32) -> i32;

/// The machine code, copied to memory of its own (a process's heap is
/// executable here, and the M33 has no instruction cache to clean), as a
/// function.
fn load(code: &Vec<u16>) -> Code {
    unsafe {
        let p = ((malloc(code.len() * 2 + 32) as usize + 31) & !31) as *mut u16;
        let mut i = 0;
        while i < code.len() {
            *p.add(i) = code[i];
            i += 1;
        }
        let entry = p as usize | 1; // Thumb
        *(&entry as *const usize as *const Code)
    }
}

/// Of the 12 steps of a render: the squares' size, the first pixel, the
/// spacing, and where the four neighbours are to guess from.
#[derive(Clone, Copy)]
struct Pass {
    size: i32,
    x: i32,
    y: i32,
    sx: i32,
    sy: i32,
    o1: i32,
    o2: i32,
}

fn passes() -> Vec<Pass> {
    let mut v = Vec::new();
    v.push(Pass { size: 8, x: 0, y: 0, sx: 8, sy: 8, o1: 0, o2: 0 });
    let mut s = 4;
    while s > 0 {
        let d = 2 * s;
        // the middles of the squares, from their corners
        v.push(Pass { size: s, x: s, y: s, sx: d, sy: d, o1: s * W + s, o2: s * W - s });
        // then the middles of the sides, from the four around them
        v.push(Pass { size: s, x: s, y: 0, sx: d, sy: d, o1: s, o2: s * W });
        v.push(Pass { size: s, x: 0, y: s, sx: d, sy: d, o1: s, o2: s * W });
        s /= 2;
    }
    v
}

/// Colours evenly spaced round a circle, 0xRRGGBB.
struct Gradient {
    name: &'static str,
    stops: &'static [u32],
}

static GRADIENTS: [Gradient; 14] = [
    Gradient { name: "CLASSIC", stops: &[0x000764, 0x206bcb, 0xedffff, 0xffaa00, 0x310230] },
    Gradient { name: "FIRE", stops: &[0x100000, 0x8a0a00, 0xff4800, 0xffc020, 0xffffd8, 0xff8000, 0x600000] },
    Gradient { name: "ICE", stops: &[0x000818, 0x003a78, 0x1090d8, 0xa0ecff, 0xffffff, 0x60a0e0, 0x102858] },
    Gradient { name: "RAINBOW", stops: &[0xff2020, 0xffb000, 0xe8ff20, 0x20e040, 0x20d0ff, 0x4040ff, 0xd030ff] },
    Gradient { name: "SUNSET", stops: &[0x160a38, 0x5a1a70, 0xc83070, 0xff7850, 0xffd890, 0xb05080] },
    Gradient { name: "FOREST", stops: &[0x04140a, 0x14502a, 0x58a040, 0xd8e890, 0xa07838, 0x302010] },
    Gradient { name: "OCEAN", stops: &[0x001028, 0x005870, 0x10b0a0, 0xc0ffe0, 0x3088b0, 0x082050] },
    Gradient { name: "NEON", stops: &[0x080010, 0xff0090, 0x200040, 0x00f0ff, 0x001030, 0xa0ff00, 0x101000] },
    Gradient { name: "GOLD", stops: &[0x140a00, 0x7a4a08, 0xe8a820, 0xfff4c0, 0xc07810, 0x3a1c00] },
    Gradient { name: "VIOLET", stops: &[0x08001c, 0x4818a0, 0xa050ff, 0xffd8ff, 0xe060b0, 0x401050] },
    Gradient { name: "CANDY", stops: &[0xff6fa8, 0xffe0ec, 0x70d8e8, 0xfff4b0, 0xb48cf0] },
    Gradient { name: "LAVA", stops: &[0x000000, 0x280000, 0xc01000, 0xffa010, 0x300400, 0x101018] },
    Gradient { name: "GREY", stops: &[0x080808, 0xffffff] },
    Gradient { name: "ZEBRA", stops: &[0x000000, 0x000000, 0xffffff, 0xffffff] },
];

struct App {
    ctx: *mut i32,
    kernels: [Code; 3],
    scaler: Code,
    passes: Vec<Pass>,
    snap: *mut u8, // the picture a zoom starts from
    // in the display's spare SRAM
    known: *mut u8,
    known2: *mut u8,
    fresh: *mut u8, // a byte an 8x8 cell: no pixel of it known at the start
    fresh2: *mut u8,

    cx: i64, // the middle, Q61
    cy: i64,
    zoom: i32,
    blocks: i32,   // the most blocks of 8 iterations, in this sweep
    floor: i32,    // the most that a pixel kept may have had: a render ends
    // with no less, or the edge of the view it was kept from would show
    auto: bool,    // more than that, while it changes the picture
    settled: bool, // it no longer does, at this zoom
    deeper: bool,  // this sweep does the undecided again
    kept: bool,    // there may be undecided ones that a zoom kept
    pixels_before: u32, // iterated in the renders before this one
    guess: bool,
    pass: usize, // where the render is
    row: i32,
    done: bool,
    redo: i32, // see kernel.rs

    pal: i32,
    turn: i32,
    repeat: i32,
    cycling: bool,
    hud: bool,
    hud_on: bool,
    under: *mut u8,

    down: [bool; 128],
    hit: [bool; 128],
    mouse_x: i32,
    mouse_y: i32,
    pointer: bool,
    pad: [i32; 4], // pan x, pan y, zoom (-32767 to 32767), buttons
    pad_there: bool,
    pad_was: i32,       // the buttons, last time
    pad_x: i32,         // panned by the stick, not yet by the picture (1/256 pixel)
    pad_y: i32,
    clicks: i32, // zooms asked for with the mouse: + in, - out
    quit: bool,

    render_us: u32,
    iters: u32,
    pixels: u32,
}

fn step(zoom: i32) -> i64 {
    3i64 << (53 - zoom)
}

impl App {
    fn new() -> App {
        unsafe {
            let mut k = Vec::new();
            let mut t = 0;
            while t < 4 {
                let mut a = asm::Asm::new();
                if t < 3 {
                    mandel(&mut a, t);
                } else {
                    scale(&mut a);
                }
                a.finish();
                k.push(load(&a.code));
                t += 1;
            }
            // the kernel's memory too: from PSRAM, its data would wait for
            // its instructions, and they for it
            let sram = sc_spare();
            let ctx = sram.add(18048) as *mut i32;
            App {
                ctx,
                kernels: [k[0], k[1], k[2]],
                scaler: k[3],
                passes: passes(),
                snap: malloc(BYTES),
                known: sram,
                known2: sram.add(8000),
                fresh: sram.add(16000),
                fresh2: sram.add(17000),
                cx: 0,
                cy: 0,
                zoom: 0,
                blocks: 24,
                floor: 0,
                auto: true,
                settled: false,
                deeper: false,
                kept: false,
                pixels_before: 0,
                guess: true,
                pass: 0,
                row: 0,
                done: false,
                redo: 0,
                pal: 0,
                turn: 0,
                repeat: 4,
                cycling: false,
                hud: true,
                hud_on: false,
                under: malloc(W as usize * 7),
                down: [false; 128],
                hit: [false; 128],
                mouse_x: W / 2,
                mouse_y: H / 2,
                pointer: false,
                pad: [0; 4],
                pad_there: false,
                pad_was: 0,
                pad_x: 0,
                pad_y: 0,
                clicks: 0,
                quit: false,
                render_us: 0,
                iters: 0,
                pixels: 0,
            }
        }
    }

    fn set(&mut self, w: usize, v: i32) {
        unsafe { *self.ctx.add(w) = v };
    }

    fn set64(&mut self, w: usize, v: i64) {
        self.set(w, v as i32);
        self.set(w + 1, (v >> 32) as i32);
    }

    fn get(&self, w: usize) -> u32 {
        unsafe { *self.ctx.add(w) as u32 }
    }

    /// The cheapest arithmetic that is exact enough for the zoom.
    fn tier(&self) -> i32 {
        if self.zoom <= 10 {
            FAST
        } else if self.zoom <= 15 {
            MID
        } else {
            DEEP
        }
    }

    // ---- the render ----

    fn restart(&mut self) {
        if !self.done {
            self.kept = true; // what it left undecided
        }
        if self.redo == 1 {
            self.redo = 0; // for the deeper sweeps, not the first
        }
        self.pass = 0;
        self.row = 0;
        self.done = false;
        self.render_us = 0;
        self.pixels_before = 0;
        self.set(ITERS, 0);
        self.deeper = false;
        // a quick picture first
        self.blocks = 24 + 6 * self.zoom;
        if !self.auto {
            self.blocks = self.blocks.min(self.floor);
        }
        self.sweep();
    }

    fn sweep(&mut self) {
        self.pass = 0;
        self.row = 0;
        self.floor = self.floor.max(self.blocks);
        self.set(DONE, 0);
        self.set(MAXED, 0);
        self.set(PROVEN, 0);
    }

    /// Nothing known: from the start.
    fn forget(&mut self) {
        unsafe {
            memset(self.known, 0, 8000);
            memset(self.fresh, 1, 1000);
        }
        self.redo = 0;
        self.restart();
        self.kept = false;
    }

    /// Goes on with the picture until it is done or the stop flag is set.
    fn render(&mut self) {
        let t = unsafe { sc_now_us() };
        let front = unsafe { sc_front() };
        let st = step(self.zoom);
        let x0 = self.cx - st * (W / 2) as i64;
        let y0 = self.cy - st * (H / 2) as i64;
        let tier = if self.deeper { self.tier().max(MID) } else { self.tier() };
        let kernel = self.kernels[tier as usize];
        let blocks = self.blocks;
        self.set(STOP, unsafe { sc_stop() } as usize as i32);
        self.set(BLOCKS, blocks);
        self.set(REDO, self.redo);
        let mut stopped = false;
        while self.pass < self.passes.len() && !stopped {
            let p = self.passes[self.pass];
            let rows = (H - p.y + p.sy - 1) / p.sy;
            self.set(SX, p.sx);
            self.set64(DCR, st * p.sx as i64);
            self.set(O1, p.o1);
            self.set(O2, p.o2);
            // squares are for a picture with nothing finer yet
            self.set(FILL, if self.deeper { 1 } else { p.size });
            // rows interlaced four ways: 0 4 8 .., 2 6 .., 1 5 .., 3 7 ..
            while self.row < rows * 4 {
                let phase = self.row / rows;
                let r = self.row % rows;
                let want = if phase == 0 {
                    0
                } else if phase == 1 {
                    2
                } else if phase == 2 {
                    1
                } else {
                    3
                };
                let r = r * 4 + want;
                if r >= rows {
                    self.row = (phase + 1) * rows;
                    continue;
                }
                let y = p.y + r * p.sy;
                let inside = y >= p.size && y + p.size < H;
                self.set(GUESS, (self.guess && p.size <= 2 && inside) as i32);
                self.set(X, p.x);
                self.set(XEND, W);
                unsafe {
                    self.set(P, front.add((y * W + p.x) as usize) as usize as i32);
                    self.set(KNOWN, self.known.add(y as usize * ROW) as usize as i32);
                    self.set(FRESH, self.fresh.add((y >> 3) as usize * ROW) as usize as i32);
                }
                self.set64(CR, x0 + st * p.x as i64);
                self.set64(CI, y0 + st * y as i64);
                if kernel(self.ctx) != 0 {
                    stopped = true;
                    break;
                }
                self.row += 1;
            }
            if !stopped {
                self.pass += 1;
                self.row = 0;
            }
        }
        self.render_us = self.render_us.wrapping_add(unsafe { sc_now_us() }.wrapping_sub(t));
        self.iters = self.get(ITERS);
        self.pixels = self.pixels_before + self.get(DONE);
        if !stopped {
            self.finished();
        }
    }

    /// A sweep ended. With pixels undecided, another does those again: with
    /// the most iterations any had, then twice as many each time, until
    /// that changes few of the picture's pixels.
    fn finished(&mut self) {
        let maxed = self.get(MAXED);
        let escaped = self.get(DONE) - maxed - self.get(PROVEN);
        let few = if self.tier() == DEEP { 250 } else { 40 };
        self.redo = 0;
        let next = if maxed == 0 && !self.kept {
            0
        } else if self.blocks < self.floor {
            self.floor
        } else if !self.auto || self.settled || self.blocks >= MAX_BLOCKS {
            0
        } else if self.deeper && escaped < few {
            0
        } else {
            self.blocks * 2
        };
        self.kept = false;
        if next == 0 {
            // (the least exact tier has left some undecided that MID can tell)
            if maxed > 0 && !self.deeper && self.tier() == FAST {
                self.deepen(self.blocks);
                return;
            }
            self.settled = self.deeper || self.settled;
            self.done = true;
            return;
        }
        self.deepen(next);
    }

    fn deepen(&mut self, blocks: i32) {
        self.blocks = blocks;
        self.redo = 1;
        self.deeper = true;
        self.pixels_before = self.pixels;
        self.sweep();
    }

    // ---- moving ----

    fn clamp(&mut self) {
        let lim = 1i64 << 62; // 2.0
        self.cx = self.cx.max(-lim).min(lim);
        self.cy = self.cy.max(-lim).min(lim);
    }

    fn swap_maps(&mut self) {
        let k = self.known;
        self.known = self.known2;
        self.known2 = k;
        let f = self.fresh;
        self.fresh = self.fresh2;
        self.fresh2 = f;
    }

    /// The picture moved by (dx, dy) pixels, multiples of 8.
    fn pan(&mut self, dx: i32, dy: i32) {
        let (ox, oy) = (self.cx, self.cy);
        let st = step(self.zoom);
        self.cx += st * dx as i64;
        self.cy += st * dy as i64;
        self.clamp();
        if self.cx != ox + st * dx as i64 || self.cy != oy + st * dy as i64 {
            self.cx = ox;
            self.cy = oy;
            return;
        }
        let n = (W - dx.abs()) as usize; // pixels kept in a row
        let from = dx.max(0) as usize;
        let to = (-dx).max(0) as usize;
        let gone = dx.abs() as usize;
        let gap = if dx > 0 { n } else { 0 }; // where the new ones are
        unsafe {
            let src = sc_front();
            let dst = sc_back();
            let mut y = 0;
            while y < H {
                let d = dst.add((y * W) as usize);
                let k = self.known2.add(y as usize * ROW);
                let sy = y + dy;
                if sy < 0 || sy >= H {
                    memset(d, 0, W as usize);
                    memset(k, 0, ROW);
                } else {
                    let s = src.add((sy * W) as usize);
                    let ks = self.known.add(sy as usize * ROW);
                    memcpy(d.add(to), s.add(from), n);
                    memcpy(k.add(to / 8), ks.add(from / 8), n / 8);
                    if gone > 0 {
                        memset(d.add(gap), 0, gone);
                        memset(k.add(gap / 8), 0, gone / 8);
                    }
                }
                y += 1;
            }
            let mut c = 0;
            while c < H / 8 {
                let f = self.fresh2.add(c as usize * ROW);
                let sc = c + dy / 8;
                memset(f, 1, ROW);
                if sc >= 0 && sc < H / 8 {
                    memcpy(f.add(to / 8), self.fresh.add(sc as usize * ROW + from / 8), n / 8);
                }
                c += 1;
            }
        }
        self.swap_maps();
        unsafe { sc_flip() };
        self.restart();
    }

    /// 16 bits of a row of known bits, from bit x (0 <= x <= 304).
    fn bits16(row: *const u8, x: i32) -> u32 {
        unsafe {
            let b = row.add((x >> 3) as usize);
            let hi = if x >> 3 < 38 { *b.add(2) as u32 } else { 0 };
            ((*b as u32 | (*b.add(1) as u32) << 8 | hi << 16) >> (x & 7) as u32) & 0xffff
        }
    }

    /// A frame of a zoom: the snapshot with its (px, py) staying there, at
    /// du (16.16) of its pixels to one of the picture's.
    fn zoom_frame(&mut self, px: i32, py: i32, du: i32) {
        let mut args = [0i32; 5];
        let one = 1 << 16;
        unsafe {
            let dst = sc_back();
            // the pixels the snapshot covers, in fours
            let mut xa = 0;
            let mut xb = W;
            if du > one {
                // rounded inwards: outside it the scaler would read past the row
                xa = (px - (px << 16) / du + 3) & !3;
                xb = (px + ((W - px) << 16) / du) & !3;
            }
            let mut y = 0;
            let mut last = -1;
            while y < H {
                let d = dst.add((y * W) as usize);
                let sy = ((py << 16) + (y - py) * du) >> 16;
                if sy < 0 || sy >= H {
                    memset(d, 0, W as usize);
                } else if sy == last {
                    memcpy(d, d.sub(W as usize), W as usize);
                } else {
                    if du > one {
                        memset(d, 0, W as usize);
                    }
                    args[0] = d.add(xa as usize) as usize as i32;
                    args[1] = self.snap.add((sy * W) as usize) as usize as i32;
                    args[2] = (px << 16) + (xa - px) * du;
                    args[3] = du;
                    args[4] = xb - xa;
                    if xb > xa {
                        (self.scaler)(args.as_mut_ptr());
                    }
                    last = sy;
                }
                y += 1;
            }
            sc_flip();
        }
    }

    /// Twice as near (or as far) with pixel (px, py) staying where it is;
    /// or near it: even, so that a quarter of the pixels are ones already known.
    fn zoom_at(&mut self, zoom_in: bool, px: i32, py: i32, slow: bool) {
        // the scaler does pixels in fours: the old picture must start at one
        let px = if zoom_in { px & !1 } else { px & !7 };
        let py = py & !1;
        if zoom_in && self.zoom >= MAX_ZOOM || !zoom_in && self.zoom <= 0 {
            return;
        }
        let old = step(self.zoom);
        let tier = self.tier();
        self.zoom += if zoom_in { 1 } else { -1 };
        let new = step(self.zoom);
        self.cx += (old - new) * (px - W / 2) as i64;
        self.cy += (old - new) * (py - H / 2) as i64;
        let (ox, oy) = (self.cx, self.cy);
        self.clamp();
        let moved = ox != self.cx || oy != self.cy;
        unsafe { memcpy(self.snap, sc_front(), BYTES) };
        // 65536 / 2^(k/10), and times: a frame each, or every second one
        let nearer = [61147, 57052, 53232, 49667, 46341, 43238, 40342, 37641, 35120, 32768];
        let farther = [70240, 75281, 80684, 86475, 92682, 99334, 106464, 114105, 122295, 131072];
        let mut i = if slow { 0 } else { 1 };
        while i < 10 {
            self.zoom_frame(px, py, if zoom_in { nearer[i] } else { farther[i] });
            i += if slow { 1 } else { 2 };
        }
        if moved {
            // the middle came back into range: nothing is where it was
            self.forget();
            return;
        }
        unsafe { memset(self.known2, 0, 8000) };
        unsafe { memset(self.fresh2, 0, 1000) };
        if zoom_in {
            self.known_nearer(px, py);
        } else {
            self.known_farther(px, py);
        }
        self.swap_maps();
        if self.tier() > tier {
            self.redo = 2; // better arithmetic may find otherwise
        }
        self.settled = false;
        self.kept = true;
        self.restart();
    }

    /// New pixel (x, y) is old (px + (x - px) / 2, ..) where that is whole.
    fn known_nearer(&mut self, px: i32, py: i32) {
        let mut y = 0;
        while y < H {
            let from = unsafe { self.known.add((py + (y - py) / 2) as usize * ROW) };
            let to = unsafe { self.known2.add(y as usize * ROW) } as *mut u32;
            let mut w = 0;
            while w < 10 {
                let mut b = Self::bits16(from, px / 2 + 16 * w);
                b = (b | b << 8) & 0x00ff00ff;
                b = (b | b << 4) & 0x0f0f0f0f;
                b = (b | b << 2) & 0x33333333;
                b = (b | b << 1) & 0x55555555;
                unsafe { *to.add(w as usize) = b };
                w += 1;
            }
            y += 2;
        }
    }

    /// New pixel (x, y) is old (2x - px, 2y - py), where there is one.
    fn known_farther(&mut self, px: i32, py: i32) {
        unsafe {
            let mut i = 0;
            while i < H / 2 {
                let from = self.known.add((2 * i) as usize * ROW) as *const u32;
                let to = self.known2.add((py / 2 + i) as usize * ROW) as *mut u32;
                let mut w = 0;
                while w < 10 {
                    let mut b = *from.add(w as usize) & 0x55555555;
                    b = (b | b >> 1) & 0x33333333;
                    b = (b | b >> 2) & 0x0f0f0f0f;
                    b = (b | b >> 4) & 0x00ff00ff;
                    b = (b | b >> 8) & 0xffff;
                    let x = px / 2 + 16 * w;
                    let at = (x >> 5) as usize;
                    let sh = (x & 31) as u32;
                    *to.add(at) |= b << sh;
                    if sh > 16 && at < 9 {
                        *to.add(at + 1) |= b >> (32 - sh);
                    }
                    w += 1;
                }
                i += 1;
            }
            // the cells with nothing of the old picture in them
            let mut c = 0;
            while c < 1000 {
                let x = c % 40 * 8;
                let y = c / 40 * 8;
                if x + 8 <= px / 2 || x >= px / 2 + W / 2 || y + 8 <= py / 2 || y >= py / 2 + H / 2 {
                    *self.fresh2.add(c as usize) = 1;
                }
                c += 1;
            }
        }
    }

    // ---- colours ----

    /// Colours 0 and 255, inside and undecided, are black; 1 to 254 go round the gradient `repeat`
    /// times, whole ones, so there is no seam.
    fn palette(&self) -> Vec<u8> {
        let g = &GRADIENTS[self.pal as usize];
        let n = g.stops.len();
        let mut rgb = vec![0u8; 768];
        let mut i = 1;
        while i <= 254 {
            let at = ((i - 1) * self.repeat + self.turn) % 254 * n as i32;
            let a = g.stops[(at / 254) as usize];
            let b = g.stops[((at / 254) as usize + 1) % n];
            let f = at % 254;
            let mut c = 0;
            while c < 3 {
                let sh = 16 - 8 * c;
                let u = (a >> sh & 255) as i32;
                let v = (b >> sh & 255) as i32;
                rgb[(i * 3 + c) as usize] = (u + (v - u) * f / 254) as u8;
                c += 1;
            }
            i += 1;
        }
        rgb
    }

    /// The palette's lightest colour, for the numbers.
    fn lightest(&self) -> u8 {
        let rgb = self.palette();
        let mut best = 1;
        let mut most = 0;
        let mut i = 1;
        while i < 256 {
            let l = rgb[3 * i] as i32 * 2 + rgb[3 * i + 1] as i32 * 5 + rgb[3 * i + 2] as i32;
            if l > most {
                most = l;
                best = i;
            }
            i += 1;
        }
        best as u8
    }

    fn set_palette(&mut self, pal: i32) {
        self.hud_hide(); // it has the old one's name and colour
        self.pal = (pal + GRADIENTS.len() as i32) % GRADIENTS.len() as i32;
        self.show_palette();
    }

    fn show_palette(&self) {
        let rgb = self.palette();
        unsafe { sc_palette(rgb.as_ptr()) };
    }

    // ---- the line of numbers ----

    fn hud_show(&mut self) {
        if !self.hud || self.hud_on {
            return;
        }
        let ms10 = self.render_us / 100;
        let rate = if self.render_us > 0 { self.iters / (self.render_us / 10 + 1) } else { 0 };
        let mode = ["Q29F", "Q29", "Q61"][self.tier() as usize];
        let s = format!(
            "{} 2^{} {} {}IT {}.{}MS {}PX {}.{}MIPS",
            GRADIENTS[self.pal as usize].name, self.zoom, mode, self.blocks * 8 + 8, ms10 / 10, ms10 % 10, self.pixels, rate / 10, rate % 10
        );
        let ink = self.lightest();
        unsafe {
            let front = sc_front();
            memcpy(self.under, front, W as usize * 7);
            memset(front, 0, W as usize * 7);
            let mut x = 1;
            for ch in s.bytes() {
                let g = glyph(ch);
                let mut i = 0;
                while i < 15 {
                    if g >> (14 - i) & 1 != 0 && x + 3 < W {
                        *front.add(((i / 3 + 1) * W + x + i % 3) as usize) = ink;
                    }
                    i += 1;
                }
                x += 4;
            }
        }
        self.hud_on = true;
    }

    fn hud_hide(&mut self) {
        if self.hud_on {
            unsafe { memcpy(sc_front(), self.under, W as usize * 7) };
            self.hud_on = false;
        }
    }

    // ---- input ----

    fn events(&mut self) {
        let (mut t, mut c, mut v) = (0, 0, 0);
        while unsafe { sc_event(&mut t, &mut c, &mut v) } != 0 {
            if t == 1 && c >= 0 && c < 128 {
                if v == 1 {
                    self.hit[c as usize] = true;
                }
                self.down[c as usize] = v != 0;
            } else if t == 1 && v == 1 && c == 0x110 {
                self.clicks += 1;
            } else if t == 1 && v == 1 && c == 0x111 {
                self.clicks -= 1;
            } else if t == 2 && (c == 0 || c == 1) {
                if c == 0 {
                    self.mouse_x = (self.mouse_x + v).max(0).min(W - 1);
                } else {
                    self.mouse_y = (self.mouse_y + v).max(0).min(H - 1);
                }
                self.pointer = true;
                unsafe { sc_pointer(self.mouse_x, self.mouse_y, 1) };
            } else if t == 2 && c == 8 {
                self.clicks += v;
            }
        }
    }

    /// The pad, as pad.h numbers its buttons: the keys they stand for, and
    /// how far the stick pans, in 8s.
    fn pad_keys(&mut self) -> (i32, i32) {
        self.pad_there = unsafe { sc_pad(self.pad.as_mut_ptr()) } != 0;
        if !self.pad_there {
            self.pad = [0; 4];
        }
        let held = self.pad[3];
        let new = held & !self.pad_was;
        self.pad_was = held;
        // left face: cycle, up: numbers, L1, R1 and Select:
        // palettes, Start: home
        for (button, key) in [(0, 46), (3, 35), (4, 24), (5, 25), (8, 25), (9, 19)] {
            if new >> button & 1 != 0 {
                self.hit[key] = true;
            }
        }
        if held >> 8 & 3 == 3 {
            self.hit[16] = true; // Select and Start: quit
        }
        self.pad_x = Self::stick(self.pad_x, self.pad[0]);
        self.pad_y = Self::stick(self.pad_y, self.pad[1]);
        let dx = self.pad_x / 2048 * 8;
        let dy = self.pad_y / 2048 * 8;
        self.pad_x -= dx * 256;
        self.pad_y -= dy * 256;
        (dx, dy)
    }

    /// A frame's way at most 6 pixels, slow near the middle.
    fn stick(sum: i32, axis: i32) -> i32 {
        let a = axis.abs();
        if a < DEAD {
            return 0;
        }
        let far = (a - DEAD) * 256 / (32767 - DEAD);
        let v = (128 + far * far / 256 * 11 + far / 2) / 2;
        sum + if axis < 0 { -v } else { v }
    }

    /// Whether key a or b is held, or was pressed since last asked.
    fn key(&mut self, a: usize, b: usize) -> bool {
        let on = self.down[a] || self.down[b] || self.hit[a] || self.hit[b];
        self.hit[a] = false;
        self.hit[b] = false;
        on
    }

    fn pressed(&mut self, a: usize) -> bool {
        let on = self.hit[a];
        self.hit[a] = false;
        on
    }

    /// What the keys ask for. The microseconds to render before asking
    /// again, or 0: nothing is held.
    fn act(&mut self) -> i32 {
        let mut slice = 0;
        let (mut dx, mut dy) = self.pad_keys();
        if self.pressed(1) || self.pressed(16) {
            self.quit = true;
        }
        if self.key(105, 30) {
            dx -= 8;
        }
        if self.key(106, 32) {
            dx += 8;
        }
        if self.key(103, 17) {
            dy -= 8;
        }
        if self.key(108, 31) {
            dy += 8;
        }
        if dx != 0 || dy != 0 {
            self.hud_hide();
            self.pan(dx, dy);
            slice = 14000;
        } else if self.pad[0].abs() >= DEAD || self.pad[1].abs() >= DEAD {
            slice = 14000;
        }
        let nearer = self.key(13, 78) | self.key(44, 104);
        let farther = self.key(12, 74) | self.key(45, 109);
        let pad_nearer = self.pad[2] < -16000 || self.pad[3] & 0x82 != 0;
        let pad_farther = self.pad[2] > 16000 || self.pad[3] & 0x44 != 0;
        if nearer != farther {
            self.hud_hide();
            self.zoom_at(nearer, W / 2, H / 2, false);
            slice = 30000;
        } else if pad_nearer != pad_farther {
            // half as fast as the keys
            self.hud_hide();
            self.zoom_at(pad_nearer, W / 2, H / 2, true);
            slice = 60000;
        } else if self.clicks != 0 {
            let near = self.clicks > 0;
            self.clicks += if near { -1 } else { 1 };
            self.hud_hide();
            self.zoom_at(near, self.mouse_x, self.mouse_y, false);
            slice = 30000;
        }
        if self.pressed(27) && self.floor < MAX_BLOCKS {
            self.hud_hide();
            self.floor *= 2;
            self.kept = true;
            self.restart();
        }
        if self.pressed(26) && self.floor > 1 {
            // fewer: only by hand from here, till home
            self.hud_hide();
            self.floor /= 2;
            self.auto = false;
            self.forget();
        }
        if self.pressed(34) {
            self.hud_hide();
            self.guess = !self.guess;
            self.forget();
        }
        if self.pressed(19) {
            self.hud_hide();
            self.home();
            self.forget();
        }
        if self.pressed(25) {
            self.set_palette(self.pal + 1);
        }
        if self.pressed(24) {
            self.set_palette(self.pal - 1);
        }
        let mut d = 0;
        while d < 10 {
            if self.pressed(2 + d as usize) {
                self.set_palette(d);
            }
            d += 1;
        }
        if self.pressed(52) && self.repeat < 32 {
            self.repeat += 1;
            self.set_palette(self.pal);
        }
        if self.pressed(51) && self.repeat > 1 {
            self.repeat -= 1;
            self.set_palette(self.pal);
        }
        if self.pressed(46) {
            self.cycling = !self.cycling;
        }
        if self.pressed(35) {
            self.hud_hide();
            self.hud = !self.hud;
        }
        slice
    }

    fn home(&mut self) {
        self.cx = -(3i64 << 59); // -0.75
        self.cy = 0;
        self.zoom = 0;
        self.floor = 0;
        self.auto = true;
        self.settled = false;
    }

    fn run(&mut self) {
        while !self.quit {
            // cleared before looking, so nothing that comes later is missed
            unsafe { sc_go() };
            if unsafe { sc_lost() } != 0 {
                self.hud_on = false;
                self.down = [false; 128];
                self.show_palette();
                self.forget();
            }
            self.events();
            let slice = self.act();
            if self.quit {
                break;
            }
            if self.cycling {
                self.turn = (self.turn + 1) % 254;
                self.show_palette();
            }
            let slice = if slice == 0 && self.cycling { 33000 } else { slice };
            // a pad's stick is never quite still, so it doesn't raise SIGIO:
            // it is looked at now and then
            let look = if slice == 0 && self.pad_there { 16000 } else { slice };
            if look != 0 {
                unsafe { sc_slice(look) };
            }
            if !self.done {
                self.render();
            }
            if self.done {
                if slice == 0 || self.cycling {
                    self.hud_show();
                }
                unsafe { sc_wait(if slice != 0 { 100 } else { 60000 }) };
            }
            unsafe { sc_slice(0) };
        }
    }

    /// Without the keyboard, for tests: + - zoom, h j k l pan, . renders,
    /// and x stops the render that follows after 3 ms, then goes on.
    fn script(&mut self, s: &str) {
        for ch in s.bytes() {
            let t = unsafe { sc_now_us() };
            match ch {
                b'+' => self.zoom_at(true, W / 2, H / 2, false),
                b'-' => self.zoom_at(false, W / 2, H / 2, true),
                b'h' => self.pan(-8, 0),
                b'l' => self.pan(8, 0),
                b'k' => self.pan(0, -8),
                b'j' => self.pan(0, 8),
                b'<' | b'>' => {
                    // corners, as the mouse can ask for
                    self.zoom_at(false, if ch == b'<' { 0 } else { W - 1 }, if ch == b'<' { 0 } else { H - 1 }, false)
                }
                b'1' => self.render(), // one sweep
                b'.' => {
                    while !self.done {
                        self.render();
                    }
                }
                _ => {}
            }
            let us = unsafe { sc_now_us() }.wrapping_sub(t);
            println!(
                "{} {} us, zoom {} tier {}, limit {}, {} pixels iterated, {} iterations",
                ch as char, us, self.zoom, self.tier(), self.blocks * 8 + 8, self.pixels, self.get(ITERS)
            );
        }
    }

    fn save(&self, path: &str) {
        let pic = unsafe { std::slice::from_raw_parts(sc_front() as *const u8, BYTES) };
        let rgb = self.palette();
        match std::fs::File::create(path) {
            Ok(mut f) => {
                if f.write_all(pic).is_err() || f.write_all(&rgb).is_err() {
                    eprintln!("glassbrot: can't write {}", path);
                }
            }
            Err(_) => eprintln!("glassbrot: can't write {}", path),
        }
    }
}

/// 3x5 pixels, the top row first, from bit 14.
fn glyph(c: u8) -> u32 {
    match c {
        b'0' => 0o75557,
        b'1' => 0o26227,
        b'2' => 0o71747,
        b'3' => 0o71717,
        b'4' => 0o55711,
        b'5' => 0o74717,
        b'6' => 0o74757,
        b'7' => 0o71122,
        b'8' => 0o75757,
        b'9' => 0o75717,
        b'.' => 0o00002,
        b'^' => 0o25000,
        b'A' => 0o25755,
        b'B' => 0o65656,
        b'C' => 0o34443,
        b'D' => 0o65556,
        b'E' => 0o74647,
        b'F' => 0o74644,
        b'G' => 0o34553,
        b'H' => 0o55755,
        b'I' => 0o72227,
        b'J' => 0o11152,
        b'K' => 0o55655,
        b'L' => 0o44447,
        b'M' => 0o57755,
        b'N' => 0o65555,
        b'O' => 0o25552,
        b'P' => 0o65644,
        b'Q' => 0o25573,
        b'R' => 0o65655,
        b'S' => 0o34216,
        b'T' => 0o72222,
        b'U' => 0o55557,
        b'V' => 0o55552,
        b'W' => 0o55775,
        b'X' => 0o55255,
        b'Y' => 0o55222,
        b'Z' => 0o71247,
        _ => 0,
    }
}

/// "-0.7436" as Q61.
fn parse(s: &str) -> i64 {
    let b = s.as_bytes();
    let neg = b.len() > 0 && b[0] == b'-';
    let mut whole = 0i64;
    let mut i = neg as usize;
    while i < b.len() && b[i] != b'.' {
        whole = whole * 10 + (b[i] - b'0') as i64;
        i += 1;
    }
    let mut frac = 0i64; // Q59
    let mut j = b.len();
    while j > i + 1 {
        j -= 1;
        frac = (((b[j] - b'0') as i64) << 59) / 10 + frac / 10;
    }
    let v = (whole << 61) + (frac << 2);
    if neg {
        -v
    } else {
        v
    }
}

/// Q61 as a decimal.
fn decimal(v: i64) -> String {
    let mut s = String::new();
    if v < 0 {
        s.push('-');
    }
    let v = if v < 0 { -v } else { v } as u64;
    let mut f = v >> 2;
    let mut i = 0;
    while i < 18 {
        s.push((b'0' + (f >> 59) as u8) as char);
        if i == 0 {
            s.push('.');
        }
        f = (f & ((1u64 << 59) - 1)) * 10;
        i += 1;
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut script = String::new();
    let mut shot = String::new();
    let mut start = (String::new(), String::new(), 0);
    let mut guess = true;
    let mut pal = 0;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--script" && i + 1 < args.len() {
            script = args[i + 1].clone();
            i += 1;
        } else if a == "--shot" && i + 1 < args.len() {
            shot = args[i + 1].clone();
            i += 1;
        } else if a == "--palette" && i + 1 < args.len() {
            pal = args[i + 1].parse::<i32>().unwrap_or(0).max(0);
            i += 1;
        } else if a == "--exact" {
            guess = false;
        } else if a == "--at" && i + 3 < args.len() {
            start = (args[i + 1].clone(), args[i + 2].clone(), args[i + 3].parse::<i32>().unwrap_or(0));
            i += 3;
        } else {
            println!("usage: glassbrot [--at RE IM ZOOM] [--exact] [--palette N] [--script KEYS] [--shot FILE]");
            println!("arrows/wasd pan, + - or z x zoom, mouse: click or wheel zooms there,");
            println!("pad: stick pans, A B or right stick zoom, L1 R1 Select palettes, X cycle, Y numbers,");
            println!("Start home, Select+Start quit;");
            println!("[ ] iterations, p o 1-0 palettes, , . bands, c cycle colours, g guessing, h numbers, r home, q quit");
            return;
        }
        i += 1;
    }
    let headless = script.len() > 0;
    if unsafe { sc_open(headless as i32) } < 0 {
        std::process::exit(1);
    }
    let mut app = App::new();
    app.home();
    app.guess = guess;
    if start.0.len() > 0 {
        app.cx = parse(&start.0);
        app.cy = parse(&start.1);
        app.zoom = start.2.max(0).min(MAX_ZOOM);
        app.clamp();
    }
    app.set_palette(pal);
    app.forget();
    if headless {
        app.script(&script);
    } else {
        app.run();
        app.hud_hide();
    }
    if shot.len() > 0 {
        app.save(&shot);
    }
    unsafe { sc_close() };
    println!("glassbrot --at {} {} {}", decimal(app.cx), decimal(app.cy), app.zoom);
}
