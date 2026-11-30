// SPDX-License-Identifier: MIT
//! Pixels and how they get painted.
//!
//! Every drawable (window or pixmap) is a buffer at device resolution: an X
//! pixel is `s` x `s` device pixels, where `s` is the server's scale (2 on most
//! high-density screens). A pixel is a u32 value whatever the depth (0x00RRGGBB
//! for depth 24, premultiplied 0xAARRGGBB for 32, the low bits for 1 to 8),
//! stored in as few bits as its depth needs (Buf).
//!
//! Shapes become spans (non-anti-aliased, for the core protocol, which
//! decides pixel by pixel center) or coverage (anti-aliased, for RENDER and
//! text), and a `Paint` puts them on a buffer through the GC's source, raster
//! function, plane mask and clip.

use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub struct Pix {
    pub w: i32, // in X pixels
    pub h: i32,
    pub s: i32,
    pub pw: i32, // in device pixels
    pub ph: i32,
    pub depth: u8,
    pub d: Buf,
}
pub type PixRef = Rc<RefCell<Pix>>;

/// A drawable's pixels, as small as their depth allows (the board's
/// screens are depth 2 or 4, and its process has 4 MiB): 8 to a byte at
/// depth 1, 2 to a byte up to depth 4, a byte up to 8, else a u32.
#[derive(Clone)]
pub enum Buf {
    /// `n` pixels of 1 or 4 bits (`bits`), the first in a byte's low bits
    Packed { bits: u8, n: usize, v: Vec<u8> },
    B8(Vec<u8>),
    B32(Vec<u32>),
}

impl Buf {
    pub fn new(depth: u8, n: usize) -> Buf {
        match depth {
            1 => Buf::Packed { bits: 1, n, v: vec![0; n.div_ceil(8)] },
            2..=4 => Buf::Packed { bits: 4, n, v: vec![0; n.div_ceil(2)] },
            5..=8 => Buf::B8(vec![0; n]),
            _ => Buf::B32(vec![0; n]),
        }
    }
    #[inline]
    pub fn get(&self, i: usize) -> u32 {
        match self {
            Buf::Packed { bits: 4, v, .. } => (v[i >> 1] >> ((i & 1) * 4) & 15) as u32,
            Buf::Packed { v, .. } => (v[i >> 3] >> (i & 7) & 1) as u32,
            Buf::B8(v) => v[i] as u32,
            Buf::B32(v) => v[i],
        }
    }
    #[inline]
    pub fn set(&mut self, i: usize, x: u32) {
        match self {
            Buf::Packed { bits: 4, v, .. } => {
                let sh = (i & 1) * 4;
                let b = &mut v[i >> 1];
                *b = (*b & !(15 << sh)) | ((x as u8 & 15) << sh);
            }
            Buf::Packed { v, .. } => {
                let b = &mut v[i >> 3];
                *b = (*b & !(1 << (i & 7))) | ((x as u8 & 1) << (i & 7));
            }
            Buf::B8(v) => v[i] = x as u8,
            Buf::B32(v) => v[i] = x,
        }
    }
    pub fn fill(&mut self, r: std::ops::Range<usize>, x: u32) {
        match self {
            Buf::Packed { bits, v, .. } => {
                // whole bytes at once in the middle, pixel by pixel at the ends
                let per = 8 / *bits as usize;
                let byte = if *bits == 4 { (x as u8 & 15) * 0x11 } else if x & 1 != 0 { 0xff } else { 0 };
                let (a, e) = (r.start, r.end);
                let (ba, be) = (a.div_ceil(per), e / per);
                if ba >= be {
                    for i in r {
                        self.set(i, x);
                    }
                    return;
                }
                v[ba..be].fill(byte);
                for i in a..ba * per {
                    self.set(i, x);
                }
                for i in be * per..e {
                    self.set(i, x);
                }
            }
            Buf::B8(v) => v[r].fill(x as u8),
            Buf::B32(v) => v[r].fill(x),
        }
    }
    /// Pixels a..a+n into out.
    pub fn read(&self, a: usize, n: usize, out: &mut Vec<u32>) {
        match self {
            Buf::Packed { .. } => out.extend((a..a + n).map(|i| self.get(i))),
            Buf::B8(v) => out.extend(v[a..a + n].iter().map(|&x| x as u32)),
            Buf::B32(v) => out.extend_from_slice(&v[a..a + n]),
        }
    }
    /// Pixels from a on into out (as many as it holds).
    pub fn read_to(&self, a: usize, out: &mut [u32]) {
        match self {
            Buf::Packed { .. } => {
                for (k, o) in out.iter_mut().enumerate() {
                    *o = self.get(a + k);
                }
            }
            Buf::B8(v) => {
                let n = out.len();
                for (o, &x) in out.iter_mut().zip(&v[a..a + n]) {
                    *o = x as u32;
                }
            }
            Buf::B32(v) => out.copy_from_slice(&v[a..a + out.len()]),
        }
    }
    /// src into the pixels from a on.
    pub fn write(&mut self, a: usize, src: &[u32]) {
        match self {
            Buf::Packed { .. } => {
                for (k, &x) in src.iter().enumerate() {
                    self.set(a + k, x);
                }
            }
            Buf::B8(v) => {
                for (d, &x) in v[a..a + src.len()].iter_mut().zip(src) {
                    *d = x as u8;
                }
            }
            Buf::B32(v) => v[a..a + src.len()].copy_from_slice(src),
        }
    }
    /// n pixels from other's b to our a.
    pub fn copy_from(&mut self, a: usize, other: &Buf, b: usize, n: usize) {
        match (self, other) {
            (Buf::B8(d), Buf::B8(s)) => d[a..a + n].copy_from_slice(&s[b..b + n]),
            (Buf::B32(d), Buf::B32(s)) => d[a..a + n].copy_from_slice(&s[b..b + n]),
            (d, s) => {
                for i in 0..n {
                    d.set(a + i, s.get(b + i));
                }
            }
        }
    }
    pub fn copy_within(&mut self, r: std::ops::Range<usize>, to: usize) {
        match self {
            Buf::Packed { .. } => {
                // in the order that reads each pixel before it is written
                let n = r.end - r.start;
                if to > r.start {
                    for k in (0..n).rev() {
                        let x = self.get(r.start + k);
                        self.set(to + k, x);
                    }
                } else {
                    for k in 0..n {
                        let x = self.get(r.start + k);
                        self.set(to + k, x);
                    }
                }
            }
            Buf::B8(v) => v.copy_within(r, to),
            Buf::B32(v) => v.copy_within(r, to),
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Buf::Packed { n, .. } => *n,
            Buf::B8(v) => v.len(),
            Buf::B32(v) => v.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Buf;

    #[test]
    fn packed_pixels() {
        for depth in [1u8, 2, 4, 8, 24] {
            let m = if depth >= 24 { 0xffffff } else { (1u32 << depth) - 1 };
            let mut b = Buf::new(depth, 37);
            for i in 0..37 {
                b.set(i, (i as u32 * 7) & m);
            }
            for i in 0..37 {
                assert_eq!(b.get(i), (i as u32 * 7) & m, "depth {depth} pixel {i}");
            }
            b.fill(3..30, 5 & m);
            assert_eq!(b.get(2), 14 & m);
            assert!((3..30).all(|i| b.get(i) == 5 & m));
            assert_eq!(b.get(30), (30 * 7) & m);
            let before: Vec<u32> = (0..37).map(|i| b.get(i)).collect();
            b.copy_within(1..20, 5);
            for k in 0..19 {
                assert_eq!(b.get(5 + k), before[1 + k], "depth {depth} moved {k}");
            }
            let mut out = Vec::new();
            b.read(4, 6, &mut out);
            assert_eq!(out, (4..10).map(|i| b.get(i)).collect::<Vec<_>>());
        }
    }
}

pub fn depth_mask(depth: u8) -> u32 {
    if depth >= 32 {
        !0
    } else {
        (1u32 << depth) - 1
    }
}

impl Pix {
    pub fn new(w: i32, h: i32, depth: u8, s: i32) -> Pix {
        let (w, h) = (w.max(1), h.max(1));
        let (pw, ph) = (w * s, h * s);
        Pix { w, h, s, pw, ph, depth, d: Buf::new(depth, (pw * ph) as usize) }
    }
    pub fn new_ref(w: i32, h: i32, depth: u8, s: i32) -> PixRef {
        Rc::new(RefCell::new(Pix::new(w, h, depth, s)))
    }
    #[inline]
    pub fn at(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.pw || y >= self.ph {
            0
        } else {
            self.d.get((y * self.pw + x) as usize)
        }
    }

    /// A new size, what was here moved by (dx, dy) X pixels.
    pub fn resize_at(&mut self, w: i32, h: i32, fill: u32, dx: i32, dy: i32) {
        let mut n = Pix::new(w, h, self.depth, self.s);
        let len = n.d.len();
        n.d.fill(0..len, fill);
        let (dx, dy) = (dx * self.s, dy * self.s);
        let x0 = dx.max(0);
        let x1 = (dx + self.pw).min(n.pw);
        if x1 > x0 {
            for y in dy.max(0)..(dy + self.ph).min(n.ph) {
                let a = (y * n.pw + x0) as usize;
                let b = ((y - dy) * self.pw + (x0 - dx)) as usize;
                let len = (x1 - x0) as usize;
                n.d.copy_from(a, &self.d, b, len);
            }
        }
        *self = n;
    }
    pub fn fill_rect_raw(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, v: u32) {
        let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), x1.min(self.pw), y1.min(self.ph));
        if x1 <= x0 {
            return; // (a rectangle right of the pixmap would index past its end)
        }
        for y in y0..y1 {
            let r = (y * self.pw) as usize;
            self.d.fill(r + x0 as usize..r + x1 as usize, v);
        }
    }
}

/// Which device pixels a drawing call may touch: rectangles (x0, y0, x1,
/// y1, device), a mask (a depth-1 pixmap with its origin in device pixels),
/// or both.
#[derive(Clone, Default)]
pub struct Clip {
    pub rects: Option<Vec<[i32; 4]>>,
    pub mask: Option<(PixRef, i32, i32)>,
}

pub enum Src {
    Solid(u32),
    Tile { p: PixRef, ox: i32, oy: i32 },
    /// fg where the stipple is set; bg (opaque stipple) or nothing elsewhere
    Stip { p: PixRef, ox: i32, oy: i32, fg: u32, bg: Option<u32>, plane: u32 },
    /// an image w x h whose top left is at (x0, y0) of the destination
    Img { d: Rc<Vec<u32>>, w: i32, h: i32, x0: i32, y0: i32 },
}

pub struct Paint {
    pub func: u8,
    pub pm: u32,
    pub src: Src,
    pub clip: Clip,
}

#[inline]
pub fn rop(func: u8, s: u32, d: u32) -> u32 {
    match func {
        0 => 0,
        1 => s & d,
        2 => s & !d,
        3 => s,
        4 => !s & d,
        5 => d,
        6 => s ^ d,
        7 => s | d,
        8 => !(s | d),
        9 => !(s ^ d),
        10 => !d,
        11 => s | !d,
        12 => !s,
        13 => !s | d,
        14 => !(s & d),
        _ => !0,
    }
}

/// Where nothing is blended (a palette, a bitmap), a pixel this covered is
/// drawn. Coverage is only text now: at 50% the thin tops of small round
/// letters vanish ("door" reads "duur"); at 25% "m" fills in.
const COVERED: u32 = 96;

#[inline]
fn lerp_px(s: u32, d: u32, c: u32) -> u32 {
    // per channel: (s * c + d * (255 - c)) / 255
    let ic = 255 - c;
    let mut out = 0;
    for sh in [0, 8, 16, 24] {
        let a = (s >> sh) & 255;
        let b = (d >> sh) & 255;
        let v = (a * c + b * ic + 127) / 255;
        out |= v << sh;
    }
    out
}

fn modp(a: i32, m: i32) -> i32 {
    let r = a % m;
    if r < 0 {
        r + m
    } else {
        r
    }
}

impl Paint {

    /// Replace any source or mask that is `dst` itself by a copy, so that
    /// painting can borrow both.
    pub fn untangle(&mut self, dst: &PixRef) {
        let snap = |p: &mut PixRef| {
            if Rc::ptr_eq(p, dst) {
                *p = Rc::new(RefCell::new(dst.borrow().clone()));
            }
        };
        match &mut self.src {
            Src::Tile { p, .. } | Src::Stip { p, .. } => snap(p),
            Src::Solid(_) | Src::Img { .. } => {}
        }
        if let Some((m, _, _)) = &mut self.clip.mask {
            snap(m);
        }
    }

    /// Paint spans (row, x0, x1) of device pixels onto dst.
    pub fn spans(&self, dst: &mut Pix, spans: &[(i32, i32, i32)]) {
        self.run(dst, spans.iter().copied(), None)
    }

    /// Paint coverage cov (bw x bh, at bx, by in device pixels): anti-aliased
    /// where the function is a plain copy, otherwise where coverage is over half.
    pub fn coverage(&self, dst: &mut Pix, bx: i32, by: i32, bw: i32, bh: i32, cov: &[u8]) {
        let rows = (0..bh).map(move |r| (by + r, bx, bx + bw));
        self.run(dst, rows, Some((bx, by, bw, cov)))
    }

    fn run(
        &self,
        dst: &mut Pix,
        spans: impl Iterator<Item = (i32, i32, i32)>,
        cov: Option<(i32, i32, i32, &[u8])>,
    ) {
        let src_pix = match &self.src {
            Src::Tile { p, .. } | Src::Stip { p, .. } => Some(p.borrow()),
            Src::Solid(_) | Src::Img { .. } => None,
        };
        let mask = self.clip.mask.as_ref().map(|(m, ox, oy)| (m.borrow(), *ox, *oy));
        let ctx = Ctx {
            src: src_pix.as_deref(),
            mask: mask.as_ref().map(|(m, x, y)| (&**m, *x, *y)),
            cov,
            dm: depth_mask(dst.depth),
            pm: self.pm & depth_mask(dst.depth),
            paletted: crate::visual::get().paletted(dst.depth),
        };
        let (pw, ph) = (dst.pw, dst.ph);
        for (y, x0, x1) in spans {
            if y < 0 || y >= ph {
                continue;
            }
            let (x0, x1) = (x0.max(0), x1.min(pw));
            if x0 >= x1 {
                continue;
            }
            match &self.clip.rects {
                None => self.piece(dst, &ctx, y, x0, x1),
                Some(rs) => {
                    for r in rs {
                        if y >= r[1] && y < r[3] && x0.max(r[0]) < x1.min(r[2]) {
                            self.piece(dst, &ctx, y, x0.max(r[0]), x1.min(r[2]));
                        }
                    }
                }
            }
        }
    }

    fn piece(&self, dst: &mut Pix, k: &Ctx, y: i32, x0: i32, x1: i32) {
        let row = (y * dst.pw) as usize;
        let simple_copy = self.func == 3 && k.pm == k.dm;
        if let (Src::Solid(v), true, None, None) = (&self.src, simple_copy, &k.mask, &k.cov) {
            dst.d.fill(row + x0 as usize..row + x1 as usize, *v & k.dm);
            return;
        }
        if let (Src::Img { d, w, x0: ix, y0: iy, .. }, true, None, None) = (&self.src, simple_copy, &k.mask, &k.cov) {
            let s = ((y - iy) * w + (x0 - ix)) as usize;
            dst.d.write(row + x0 as usize, &d[s..s + (x1 - x0) as usize]);
            return;
        }
        for x in x0..x1 {
            if let Some((m, ox, oy)) = k.mask {
                if m.at(x - ox, y - oy) & 1 == 0 {
                    continue;
                }
            }
            let c = match k.cov {
                Some((bx, by, bw, cv)) => {
                    let c = cv[((y - by) * bw + (x - bx)) as usize] as u32;
                    if c == 0 {
                        continue;
                    }
                    c
                }
                None => 255,
            };
            let s = match &self.src {
                Src::Solid(v) => *v,
                Src::Tile { ox, oy, .. } => {
                    let t = k.src.unwrap();
                    t.d.get((modp(y - oy, t.ph) * t.pw + modp(x - ox, t.pw)) as usize)
                }
                Src::Img { d, w, x0: ix, y0: iy, .. } => d[((y - iy) * w + (x - ix)) as usize],
                Src::Stip { ox, oy, fg, bg, plane, .. } => {
                    let t = k.src.unwrap();
                    let bit = t.d.get((modp(y - oy, t.ph) * t.pw + modp(x - ox, t.pw)) as usize) & plane != 0;
                    if bit {
                        *fg
                    } else if let Some(b) = bg {
                        *b
                    } else {
                        continue;
                    }
                }
            };
            let i = row + x as usize;
            let d = dst.d.get(i);
            let v = if simple_copy && c == 255 {
                s & k.dm
            } else if simple_copy && dst.depth != 1 && !k.paletted {
                // anti-aliased, except on a palette, which has no colours
                // between two others: there coverage over half is all or none
                lerp_px(s, d, c) & k.dm
            } else if c >= COVERED {
                let r = rop(self.func, s, d);
                ((r & k.pm) | (d & !k.pm)) & k.dm
            } else {
                continue;
            };
            dst.d.set(i, v);
        }
    }
}

struct Ctx<'a> {
    src: Option<&'a Pix>,
    mask: Option<(&'a Pix, i32, i32)>,
    cov: Option<(i32, i32, i32, &'a [u8])>,
    dm: u32,
    pm: u32,
    paletted: bool,
}

pub type Pt = (f64, f64);

/// Non-anti-aliased fill of polygons (device coordinates): a pixel is in if
/// its center is, by the even-odd or the winding rule. Calls `f(row, x0, x1)`.
pub fn fill_polys(polys: &[Vec<Pt>], evenodd: bool, w: i32, h: i32, mut f: impl FnMut(i32, i32, i32)) {
    struct E {
        x0: f64,
        y0: f64,
        y1: f64,
        k: f64,
        dir: i32,
    }
    let mut es = Vec::new();
    let (mut miny, mut maxy) = (f64::MAX, f64::MIN);
    for p in polys {
        let n = p.len();
        if n < 2 {
            continue;
        }
        for i in 0..n {
            let (a, b) = (p[i], p[(i + 1) % n]);
            if a.1 == b.1 {
                continue;
            }
            let (lo, hi, dir) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
            miny = miny.min(lo.1);
            maxy = maxy.max(hi.1);
            es.push(E { x0: lo.0, y0: lo.1, y1: hi.1, k: (hi.0 - lo.0) / (hi.1 - lo.1), dir });
        }
    }
    if es.is_empty() {
        return;
    }
    let r0 = ((miny - 0.5).ceil() as i32).max(0);
    let r1 = (((maxy - 0.5).ceil() as i32) - 1).min(h - 1);
    let mut xs: Vec<(f64, i32)> = Vec::new();
    for r in r0..=r1 {
        let yc = r as f64 + 0.5;
        xs.clear();
        for e in &es {
            if yc >= e.y0 && yc < e.y1 {
                xs.push((e.x0 + (yc - e.y0) * e.k, e.dir));
            }
        }
        xs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut wind = 0;
        for i in 0..xs.len() {
            let before = if evenodd { wind & 1 != 0 } else { wind != 0 };
            wind += if evenodd { 1 } else { xs[i].1 };
            let after = if evenodd { wind & 1 != 0 } else { wind != 0 };
            if !before && after {
                // an inside run starts at xs[i]; find where it ends
                let xa = xs[i].0;
                let mut j = i + 1;
                let mut wj = wind;
                while j < xs.len() {
                    wj += if evenodd { 1 } else { xs[j].1 };
                    let inside = if evenodd { wj & 1 != 0 } else { wj != 0 };
                    if !inside {
                        break;
                    }
                    j += 1;
                }
                let xb = if j < xs.len() { xs[j].0 } else { xa };
                let p0 = ((xa - 0.5).ceil() as i32).max(0);
                let p1 = ((xb - 0.5).ceil() as i32).min(w);
                if p0 < p1 {
                    f(r, p0, p1);
                }
            }
        }
    }
}

/// Spans of polygons as a vector.
pub fn poly_spans(polys: &[Vec<Pt>], evenodd: bool, w: i32, h: i32) -> Vec<(i32, i32, i32)> {
    let mut v = Vec::new();
    fill_polys(polys, evenodd, w, h, |y, a, b| v.push((y, a, b)));
    v
}

fn area(p: &[Pt]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1).sum::<f64>() / 2.0
}

/// Make a polygon wind the same way as every other, so that a set of them
/// filled by the winding rule is their union.
pub fn orient(mut p: Vec<Pt>) -> Vec<Pt> {
    if area(&p) < 0.0 {
        p.reverse();
    }
    p
}

pub fn circle(cx: f64, cy: f64, r: f64) -> Vec<Pt> {
    let n = ((r * 1.5) as usize).clamp(8, 256);
    (0..n)
        .map(|i| {
            let t = i as f64 / n as f64 * std::f64::consts::TAU;
            (cx + r * t.cos(), cy + r * t.sin())
        })
        .collect()
}

/// A line through pts as polygons whose union is the stroke. Width in device
/// pixels; cap and join as X numbers them (cap: 0 NotLast, 1 Butt, 2 Round,
/// 3 Projecting; join: 0 Miter, 1 Round, 2 Bevel).
pub fn stroke(pts: &[Pt], closed: bool, width: f64, cap: u8, join: u8) -> Vec<Vec<Pt>> {
    let hw = width / 2.0;
    let mut out = Vec::new();
    let mut p: Vec<Pt> = Vec::with_capacity(pts.len());
    for &q in pts {
        if p.last().is_none_or(|l: &Pt| (l.0 - q.0).abs() > 1e-9 || (l.1 - q.1).abs() > 1e-9) {
            p.push(q);
        }
    }
    if closed && p.len() > 2 && p[0] == *p.last().unwrap() {
        p.pop();
    }
    if p.is_empty() {
        return out;
    }
    if p.len() == 1 {
        let (x, y) = p[0];
        if cap == 2 {
            out.push(circle(x, y, hw));
        } else {
            out.push(vec![(x - hw, y - hw), (x + hw, y - hw), (x + hw, y + hw), (x - hw, y + hw)]);
        }
        return out;
    }
    let n = p.len();
    let nseg = if closed { n } else { n - 1 };
    let dirs: Vec<Pt> = (0..nseg)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let l = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            ((b.0 - a.0) / l, (b.1 - a.1) / l)
        })
        .collect();
    for i in 0..nseg {
        let (mut a, mut b) = (p[i], p[(i + 1) % n]);
        let d = dirs[i];
        if !closed && cap == 3 {
            if i == 0 {
                a = (a.0 - d.0 * hw, a.1 - d.1 * hw);
            }
            if i == nseg - 1 {
                b = (b.0 + d.0 * hw, b.1 + d.1 * hw);
            }
        }
        let nx = (-d.1 * hw, d.0 * hw);
        out.push(orient(vec![
            (a.0 + nx.0, a.1 + nx.1),
            (b.0 + nx.0, b.1 + nx.1),
            (b.0 - nx.0, b.1 - nx.1),
            (a.0 - nx.0, a.1 - nx.1),
        ]));
    }
    if !closed && cap == 2 {
        out.push(circle(p[0].0, p[0].1, hw));
        out.push(circle(p[n - 1].0, p[n - 1].1, hw));
    }
    // joins
    let njoin = if closed { n } else { n.saturating_sub(2) };
    for k in 0..njoin {
        let (i1, i2) = if closed { ((k + n - 1) % n, k) } else { (k, k + 1) };
        let c = p[if closed { k } else { k + 1 }];
        let (d1, d2) = (dirs[i1], dirs[i2]);
        let cross = d1.0 * d2.1 - d1.1 * d2.0;
        if cross.abs() < 1e-9 && d1.0 * d2.0 + d1.1 * d2.1 > 0.0 {
            continue;
        }
        if join == 1 {
            out.push(circle(c.0, c.1, hw));
            continue;
        }
        // the outer side
        let sgn = if cross > 0.0 { -1.0 } else { 1.0 };
        let n1 = (-d1.1 * hw * sgn, d1.0 * hw * sgn);
        let n2 = (-d2.1 * hw * sgn, d2.0 * hw * sgn);
        let a = (c.0 + n1.0, c.1 + n1.1);
        let b = (c.0 + n2.0, c.1 + n2.1);
        // miter: where the two outer edges meet, if the angle isn't too sharp
        // (X's limit: 11 degrees between the lines)
        let cosang = -(d1.0 * d2.0 + d1.1 * d2.1);
        let ang = cosang.clamp(-1.0, 1.0).acos();
        if join == 0 && ang > 11f64.to_radians() {
            let denom = d1.0 * d2.1 - d1.1 * d2.0;
            if denom.abs() > 1e-12 {
                let t = ((b.0 - a.0) * d2.1 - (b.1 - a.1) * d2.0) / denom;
                let tip = (a.0 + d1.0 * t, a.1 + d1.1 * t);
                out.push(orient(vec![c, a, tip, b]));
                continue;
            }
        }
        out.push(orient(vec![c, a, b]));
    }
    out
}

/// Points along an arc of the ellipse (cx, cy, rx, ry), from angle a1 for
/// a2, X's way: 1/64 degrees, counterclockwise, the angle being the true one
/// from the center (not the ellipse's parameter).
pub fn arc_points(cx: f64, cy: f64, rx: f64, ry: f64, a1: i32, a2: i32) -> Vec<Pt> {
    let full = a2.abs() >= 360 * 64;
    let th1 = (a1 as f64 / 64.0).to_radians();
    let th2 = ((a1 + a2) as f64 / 64.0).to_radians();
    let param = |th: f64| (rx * th.sin()).atan2(ry * th.cos());
    let t1 = param(th1);
    let mut dt = if full {
        std::f64::consts::TAU
    } else {
        let mut d = param(th2) - t1;
        let tau = std::f64::consts::TAU;
        // whole turns in a2 (beyond the first) don't matter; match its direction
        if a2 > 0 {
            while d <= 0.0 {
                d += tau;
            }
            while d > tau {
                d -= tau;
            }
        } else {
            while d >= 0.0 {
                d -= tau;
            }
            while d < -tau {
                d += tau;
            }
        }
        d
    };
    if a2 == 0 {
        dt = 0.0;
    }
    let n = (((rx + ry) * dt.abs() / 2.0).ceil() as usize).clamp(4, 4000);
    let cnt = if full { n } else { n + 1 };
    (0..cnt)
        .map(|i| {
            let t = t1 + dt * i as f64 / n as f64;
            (cx + rx * t.cos(), cy - ry * t.sin())
        })
        .collect()
}
