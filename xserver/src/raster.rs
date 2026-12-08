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
/// depth 1, 4 at depth 2, 2 up to depth 4, a byte up to 8, else a u32.
#[derive(Clone)]
pub enum Buf {
    /// `n` pixels of 1, 2 or 4 bits (`bits`): at 2 and 4, the first in a
    /// byte's top bits (as the glass framebuffer has them); at 1, in its
    /// low bit
    Packed {
        bits: u8,
        n: usize,
        v: Mem,
    },
    B8(Vec<u8>),
    B32(Vec<u32>),
}

/// Packed pixels' bytes: the process's own, or memory it was given (the
/// glass framebuffer, `Mem::raw`). A copy is always the process's own.
pub enum Mem {
    Own(Vec<u8>),
    #[cfg(any(target_os = "linux", test))]
    Raw(*mut u8, usize),
}

impl Mem {
    /// `len` bytes at `p`.
    ///
    /// # Safety
    /// They stay valid, and nothing else holds a reference to them, for as
    /// long as this does.
    #[cfg(any(target_os = "linux", test))]
    pub unsafe fn raw(p: *mut u8, len: usize) -> Mem {
        Mem::Raw(p, len)
    }
}

impl Clone for Mem {
    fn clone(&self) -> Mem {
        Mem::Own(self.to_vec())
    }
}

impl std::ops::Deref for Mem {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Mem::Own(v) => v,
            // SAFETY: `raw`'s contract.
            #[cfg(any(target_os = "linux", test))]
            Mem::Raw(p, n) => unsafe { std::slice::from_raw_parts(*p, *n) },
        }
    }
}

impl std::ops::DerefMut for Mem {
    fn deref_mut(&mut self) -> &mut [u8] {
        match self {
            Mem::Own(v) => v,
            // SAFETY: `raw`'s contract.
            #[cfg(any(target_os = "linux", test))]
            Mem::Raw(p, n) => unsafe { std::slice::from_raw_parts_mut(*p, *n) },
        }
    }
}

/// Packed pixel i's byte and shift: at 2 and 4 bits the first pixel of a
/// byte in its top bits, at 1 in its low bit.
#[inline]
fn px_at(bits: u8, i: usize) -> (usize, u32) {
    match bits {
        4 => (i >> 1, ((!i & 1) * 4) as u32),
        2 => (i >> 2, ((3 - (i & 3)) * 2) as u32),
        _ => (i >> 3, (i & 7) as u32),
    }
}

#[inline]
fn px_get(v: &[u8], bits: u8, i: usize) -> u32 {
    let (b, sh) = px_at(bits, i);
    (v[b] >> sh) as u32 & ((1 << bits) - 1)
}

#[inline]
fn px_set(v: &mut [u8], bits: u8, i: usize, x: u32) {
    let (b, sh) = px_at(bits, i);
    let m = ((1u32 << bits) - 1) as u8;
    v[b] = (v[b] & !(m << sh)) | ((x as u8 & m) << sh);
}

/// n zeroes, or None if the heap hasn't room (a request for a big pixmap
/// is then refused instead of ending the server).
fn zeroed<T: Clone + Default>(n: usize) -> Option<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).ok()?;
    v.resize(n, T::default());
    Some(v)
}

impl Buf {
    /// `new`, or None if the heap hasn't room for it.
    pub fn try_new(depth: u8, n: usize) -> Option<Buf> {
        Some(match depth {
            1 => Buf::Packed {
                bits: 1,
                n,
                v: Mem::Own(zeroed(n.div_ceil(8))?),
            },
            2 => Buf::Packed {
                bits: 2,
                n,
                v: Mem::Own(zeroed(n.div_ceil(4))?),
            },
            3..=4 => Buf::Packed {
                bits: 4,
                n,
                v: Mem::Own(zeroed(n.div_ceil(2))?),
            },
            5..=8 => Buf::B8(zeroed(n)?),
            _ => Buf::B32(zeroed(n)?),
        })
    }

    pub fn new(depth: u8, n: usize) -> Buf {
        match depth {
            1 => Buf::Packed {
                bits: 1,
                n,
                v: Mem::Own(vec![0; n.div_ceil(8)]),
            },
            2 => Buf::Packed {
                bits: 2,
                n,
                v: Mem::Own(vec![0; n.div_ceil(4)]),
            },
            3..=4 => Buf::Packed {
                bits: 4,
                n,
                v: Mem::Own(vec![0; n.div_ceil(2)]),
            },
            5..=8 => Buf::B8(vec![0; n]),
            _ => Buf::B32(vec![0; n]),
        }
    }
    #[inline]
    pub fn get(&self, i: usize) -> u32 {
        match self {
            Buf::Packed { bits, v, .. } => px_get(v, *bits, i),
            Buf::B8(v) => v[i] as u32,
            Buf::B32(v) => v[i],
        }
    }
    #[inline]
    pub fn set(&mut self, i: usize, x: u32) {
        match self {
            Buf::Packed { bits, v, .. } => px_set(v, *bits, i, x),
            Buf::B8(v) => v[i] = x as u8,
            Buf::B32(v) => v[i] = x,
        }
    }
    pub fn fill(&mut self, r: std::ops::Range<usize>, x: u32) {
        match self {
            Buf::Packed { bits, v, .. } => {
                // whole bytes at once in the middle, pixel by pixel at the ends
                let bits = *bits;
                let per = 8 / bits as usize;
                let byte = match bits {
                    4 => (x as u8 & 15) * 0x11,
                    2 => (x as u8 & 3) * 0x55,
                    _ => (x as u8 & 1).wrapping_neg(),
                };
                let (a, e) = (r.start, r.end);
                let (ba, be) = (a.div_ceil(per), e / per);
                if ba >= be {
                    for i in r {
                        px_set(v, bits, i, x);
                    }
                    return;
                }
                v[ba..be].fill(byte);
                for i in a..ba * per {
                    px_set(v, bits, i, x);
                }
                for i in be * per..e {
                    px_set(v, bits, i, x);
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
            Buf::Packed { bits: 4, v, .. } => {
                // two pixels a byte, the first in the top bits
                let mut o = out.iter_mut();
                let mut i = a;
                if i & 1 == 1 {
                    match o.next() {
                        Some(x) => *x = (v[i >> 1] & 15) as u32,
                        None => return,
                    }
                    i += 1;
                }
                for &b in &v[i >> 1..] {
                    match o.next() {
                        Some(x) => *x = (b >> 4) as u32,
                        None => return,
                    }
                    match o.next() {
                        Some(x) => *x = (b & 15) as u32,
                        None => return,
                    }
                }
            }
            Buf::Packed { bits, v, .. } => {
                for (k, o) in out.iter_mut().enumerate() {
                    *o = px_get(v, *bits, a + k);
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
            Buf::Packed { bits, v, .. } => {
                for (k, &x) in src.iter().enumerate() {
                    px_set(v, *bits, a + k, x);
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
            // packed alike, in the same place in their bytes: whole bytes
            (d @ Buf::Packed { .. }, s @ Buf::Packed { .. }) if packed_alike(d, s, a, b) => {
                let per = d.per_byte();
                let lead = ((per - a % per) % per).min(n);
                for i in 0..lead {
                    d.set(a + i, s.get(b + i));
                }
                let (a2, b2) = (a + lead, b + lead);
                let bytes = (n - lead) / per;
                if let (Buf::Packed { v: dv, .. }, Buf::Packed { v: sv, .. }) = (&mut *d, s) {
                    dv[a2 / per..a2 / per + bytes].copy_from_slice(&sv[b2 / per..b2 / per + bytes]);
                }
                for i in lead + bytes * per..n {
                    d.set(a + i, s.get(b + i));
                }
            }
            (d, s) => {
                for i in 0..n {
                    d.set(a + i, s.get(b + i));
                }
            }
        }
    }
    /// Pixels to a byte (Packed), else 1.
    fn per_byte(&self) -> usize {
        match self {
            Buf::Packed { bits, .. } => 8 / *bits as usize,
            _ => 1,
        }
    }
    pub fn copy_within(&mut self, r: std::ops::Range<usize>, to: usize) {
        match self {
            Buf::Packed { bits, v, .. }
                if r.start.abs_diff(to).is_multiple_of(8 / *bits as usize) =>
            {
                // in the same place in their bytes: whole bytes in the middle
                let per = 8 / *bits as usize;
                let n = r.end - r.start;
                let lead = ((per - r.start % per) % per).min(n);
                let bytes = (n - lead) / per;
                let (s0, d0) = ((r.start + lead) / per, (to + lead) / per);
                let tail = lead + bytes * per..n;
                let (bits, start) = (*bits, r.start);
                // the ends pixel by pixel, after the bytes when moving up
                // (the bytes don't overlap the ends' pixels in a way that
                // matters: each end is outside the byte run on both sides)
                let px = |this: &mut [u8], k: usize| {
                    let x = px_get(this, bits, start + k);
                    px_set(this, bits, to + k, x);
                };
                if to > start {
                    for k in tail.clone().rev() {
                        px(v, k);
                    }
                    v.copy_within(s0..s0 + bytes, d0);
                    for k in (0..lead).rev() {
                        px(v, k);
                    }
                } else {
                    for k in 0..lead {
                        px(v, k);
                    }
                    v.copy_within(s0..s0 + bytes, d0);
                    for k in tail {
                        px(v, k);
                    }
                }
            }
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
    /// The bytes its pixels take.
    pub fn bytes(&self) -> usize {
        match self {
            Buf::Packed { bits, n, .. } => (n * *bits as usize).div_ceil(8),
            Buf::B8(v) => v.len(),
            Buf::B32(v) => v.len() * 4,
        }
    }
}

/// Both packed with the same bits, pixels a and b in the same place in
/// their bytes.
fn packed_alike(d: &Buf, s: &Buf, a: usize, b: usize) -> bool {
    match (d, s) {
        (Buf::Packed { bits: x, .. }, Buf::Packed { bits: y, .. }) => {
            x == y && a % (8 / *x as usize) == b % (8 / *x as usize)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{Buf, Mem};

    #[allow(dead_code)]
    fn fill_polys_f64(
        polys: &[Vec<super::Pt>],
        evenodd: bool,
        w: i32,
        h: i32,
        mut f: impl FnMut(i32, i32, i32),
    ) {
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
                es.push(E {
                    x0: lo.0,
                    y0: lo.1,
                    y1: hi.1,
                    k: (hi.0 - lo.0) / (hi.1 - lo.1),
                    dir,
                });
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

    #[test]
    fn fixed_fill_matches_float() {
        let mut seed = 12345u32;
        let mut rnd = |m: f64| {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            (seed >> 8) as f64 / (1u32 << 24) as f64 * m
        };
        let mut diff = 0;
        let mut total = 0;
        for _ in 0..300 {
            let n = 3 + (rnd(6.0) as usize);
            let p: Vec<(f64, f64)> = (0..n)
                .map(|_| (rnd(700.0) - 30.0, rnd(520.0) - 20.0))
                .collect();
            for evenodd in [false, true] {
                let polys = vec![p.clone()];
                let mut a = Vec::new();
                fill_polys_f64(&polys, evenodd, 640, 480, |y, x0, x1| a.push((y, x0, x1)));
                let mut b = Vec::new();
                super::fill_polys(&polys, evenodd, 640, 480, |y, x0, x1| b.push((y, x0, x1)));
                a.sort();
                b.sort();
                total += a.len();
                // fixed point may move an end by a pixel where a centre is
                // within rounding of an edge: the covered pixels agree to a
                // pixel a row or so
                let px =
                    |v: &Vec<(i32, i32, i32)>| v.iter().map(|s| (s.2 - s.1) as i64).sum::<i64>();
                let rows = a.len().max(b.len()) as i64;
                if (px(&a) - px(&b)).abs() > rows / 20 + 2 {
                    diff += 1;
                }
            }
        }
        assert!(diff == 0, "{diff} of 600 fills differ (spans {total})");
    }

    #[test]
    fn packed_copies() {
        for bits in [1u8, 2, 4] {
            let m = (1u32 << bits) - 1;
            let n = 61;
            for a in 0..9 {
                for b in 0..9 {
                    for len in [0usize, 1, 3, 8, 17, 40] {
                        let mut s = Buf::new(bits, n);
                        let mut d = Buf::new(bits, n);
                        for i in 0..n {
                            s.set(i, (i as u32 * 5 + 1) & m);
                            d.set(i, (i as u32 * 3) & m);
                        }
                        let mut want: Vec<u32> = (0..n).map(|i| d.get(i)).collect();
                        for i in 0..len {
                            want[a + i] = s.get(b + i);
                        }
                        d.copy_from(a, &s, b, len);
                        assert_eq!(
                            (0..n).map(|i| d.get(i)).collect::<Vec<_>>(),
                            want,
                            "copy_from bits {bits} a {a} b {b} n {len}"
                        );
                        // within one buffer
                        let mut w: Vec<u32> = (0..n).map(|i| s.get(i)).collect();
                        let orig = w.clone();
                        w[a..a + len].copy_from_slice(&orig[b..b + len]);
                        let mut t = s.clone();
                        t.copy_within(b..b + len, a);
                        assert_eq!(
                            (0..n).map(|i| t.get(i)).collect::<Vec<_>>(),
                            w,
                            "copy_within bits {bits} from {b} to {a} n {len}"
                        );
                        // read_to
                        let mut out = vec![0u32; len];
                        s.read_to(b, &mut out);
                        assert_eq!(
                            out,
                            orig[b..b + len].to_vec(),
                            "read_to bits {bits} at {b} n {len}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn packed_pixels() {
        for depth in [1u8, 2, 4, 8, 24] {
            let m = if depth >= 24 {
                0xffffff
            } else {
                (1u32 << depth) - 1
            };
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

    /// 2-bit pixels as the glass framebuffer has them: the first in a
    /// byte's top bits; and packed pixels over memory given (`Mem::raw`).
    #[test]
    fn two_bits_in_place() {
        let mut bytes = [0u8; 4];
        // SAFETY: `bytes` outlives `b`, which is the only user.
        let mut b = Buf::Packed {
            bits: 2,
            n: 16,
            v: unsafe { Mem::raw(bytes.as_mut_ptr(), 4) },
        };
        for (i, x) in [0, 1, 2, 3, 3, 0].into_iter().enumerate() {
            b.set(i, x);
        }
        b.fill(8..16, 2);
        let copy = b.clone();
        drop(b);
        assert_eq!(bytes, [0b00_01_10_11, 0b11_00_00_00, 0xaa, 0xaa]);
        assert_eq!(copy.get(4), 3);
        assert!(
            matches!(copy, Buf::Packed { v: Mem::Own(_), .. }),
            "a copy is the process's own"
        );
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
        Pix {
            w,
            h,
            s,
            pw,
            ph,
            depth,
            d: Buf::new(depth, (pw * ph) as usize),
        }
    }
    pub fn new_ref(w: i32, h: i32, depth: u8, s: i32) -> PixRef {
        Rc::new(RefCell::new(Pix::new(w, h, depth, s)))
    }
    /// A window's pixels while all of it is on the screen: its size, but
    /// no buffer (`wake` makes one when part of it can't be seen).
    pub fn dormant(w: i32, h: i32, depth: u8, s: i32) -> Pix {
        let (w, h) = (w.max(1), h.max(1));
        Pix {
            w,
            h,
            s,
            pw: w * s,
            ph: h * s,
            depth,
            d: Buf::new(depth, 0),
        }
    }
    pub fn dormant_ref(w: i32, h: i32, depth: u8, s: i32) -> PixRef {
        Rc::new(RefCell::new(Pix::dormant(w, h, depth, s)))
    }
    /// Has a buffer (isn't `dormant`).
    pub fn awake(&self) -> bool {
        self.d.len() == (self.pw * self.ph) as usize
    }
    /// A buffer for a dormant one (zeroes: black).
    pub fn wake(&mut self) {
        if !self.awake() {
            self.d = Buf::new(self.depth, (self.pw * self.ph) as usize);
        }
    }
    /// The buffer given back: dormant.
    pub fn sleep(&mut self) {
        if self.awake() {
            self.d = Buf::new(self.depth, 0);
        }
    }
    /// `new_ref`, or None if the heap hasn't room for its pixels.
    pub fn try_new_ref(w: i32, h: i32, depth: u8, s: i32) -> Option<PixRef> {
        let (w, h) = (w.max(1), h.max(1));
        let (pw, ph) = (w * s, h * s);
        let d = Buf::try_new(depth, (pw as usize).checked_mul(ph as usize)?)?;
        Some(Rc::new(RefCell::new(Pix {
            w,
            h,
            s,
            pw,
            ph,
            depth,
            d,
        })))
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
        if !self.awake() {
            *self = Pix::dormant(w, h, self.depth, self.s);
            return;
        }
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

#[derive(Clone)]
pub enum Src {
    Solid(u32),
    Tile {
        p: PixRef,
        ox: i32,
        oy: i32,
    },
    /// fg where the stipple is set; bg (opaque stipple) or nothing elsewhere
    Stip {
        p: PixRef,
        ox: i32,
        oy: i32,
        fg: u32,
        bg: Option<u32>,
        plane: u32,
    },
    /// an image w wide whose top left is at (x0, y0) of the destination
    Img {
        d: Rc<Vec<u32>>,
        w: i32,
        x0: i32,
        y0: i32,
    },
}

#[derive(Clone)]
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
    /// The same paint for a destination whose (0, 0) is at (dx, dy) of
    /// another: its source's and clip's origins moved with it.
    pub fn shifted(mut self, dx: i32, dy: i32) -> Paint {
        match &mut self.src {
            Src::Solid(_) => {}
            Src::Tile { ox, oy, .. } | Src::Stip { ox, oy, .. } => {
                *ox += dx;
                *oy += dy;
            }
            Src::Img { x0, y0, .. } => {
                *x0 += dx;
                *y0 += dy;
            }
        }
        if let Some(rs) = &mut self.clip.rects {
            *rs = crate::region::shift(rs, dx, dy);
        }
        if let Some((_, x, y)) = &mut self.clip.mask {
            *x += dx;
            *y += dy;
        }
        self
    }

    /// The same paint, only inside rs too.
    pub fn clipped(mut self, rs: &[crate::region::R]) -> Paint {
        self.clip.rects = Some(match &self.clip.rects {
            None => rs.to_vec(),
            Some(c) => crate::region::and(c, rs),
        });
        self
    }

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
        let mask = self
            .clip
            .mask
            .as_ref()
            .map(|(m, ox, oy)| (m.borrow(), *ox, *oy));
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
        if let (
            Src::Img {
                d,
                w,
                x0: ix,
                y0: iy,
                ..
            },
            true,
            None,
            None,
        ) = (&self.src, simple_copy, &k.mask, &k.cov)
        {
            let s = ((y - iy) * w + (x0 - ix)) as usize;
            dst.d
                .write(row + x0 as usize, &d[s..s + (x1 - x0) as usize]);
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
                Src::Img {
                    d,
                    w,
                    x0: ix,
                    y0: iy,
                    ..
                } => d[((y - iy) * w + (x - ix)) as usize],
                Src::Stip {
                    ox,
                    oy,
                    fg,
                    bg,
                    plane,
                    ..
                } => {
                    let t = k.src.unwrap();
                    let bit =
                        t.d.get((modp(y - oy, t.ph) * t.pw + modp(x - ox, t.pw)) as usize) & plane
                            != 0;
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
pub fn fill_polys(
    polys: &[Vec<Pt>],
    evenodd: bool,
    w: i32,
    h: i32,
    mut f: impl FnMut(i32, i32, i32),
) {
    // In 16.16 fixed point, an active list of edges stepped a row at a
    // time: the board has no FPU (floats are library calls), so the points
    // are turned into integers once and nothing per row is a float.
    struct E {
        r0: i32, // the first and last+1 rows whose centres it crosses
        r1: i32,
        x: i64, // x at row r0's centre, then the current row's
        k: i64, // x per row
        dir: i32,
    }
    const ONE: i64 = 1 << 16;
    let fx = |v: f64| (v * ONE as f64) as i64;
    let mut es: Vec<E> = Vec::new();
    for p in polys {
        let n = p.len();
        if n < 2 {
            continue;
        }
        let q: Vec<(i64, i64)> = p.iter().map(|&(x, y)| (fx(x), fx(y))).collect();
        for i in 0..n {
            let (a, b) = (q[i], q[(i + 1) % n]);
            if a.1 == b.1 {
                continue;
            }
            let (lo, hi, dir) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
            // rows r with lo.y <= r + 0.5 < hi.y
            let r0 = (lo.1 - ONE / 2 + ONE - 1).div_euclid(ONE);
            let r1 = (hi.1 - ONE / 2 + ONE - 1).div_euclid(ONE);
            if r0 >= r1 {
                continue;
            }
            let k = (hi.0 - lo.0) * ONE / (hi.1 - lo.1);
            let x = lo.0 + ((r0 * ONE + ONE / 2 - lo.1) * k).div_euclid(ONE);
            es.push(E {
                r0: r0.clamp(-1, h as i64) as i32,
                r1: r1.clamp(-1, h as i64) as i32,
                x,
                k,
                dir,
            });
            // rows above the screen: step x down to row 0
            let e = es.last_mut().unwrap();
            if r0 < 0 && r1 > 0 {
                e.x += -r0 * e.k;
                e.r0 = 0;
            }
        }
    }
    es.retain(|e| e.r0 < e.r1 && e.r1 > 0 && e.r0 < h);
    if es.is_empty() {
        return;
    }
    es.sort_by_key(|e| e.r0);
    let mut active: Vec<usize> = Vec::new();
    let mut xs: Vec<(i64, i32)> = Vec::new();
    let mut next = 0;
    let mut r = es[0].r0.max(0);
    let last = es.iter().map(|e| e.r1).max().unwrap().min(h);
    while r < last {
        while next < es.len() && es[next].r0 <= r {
            active.push(next);
            next += 1;
        }
        active.retain(|&i| es[i].r1 > r);
        if active.is_empty() {
            if next >= es.len() {
                break;
            }
            r = es[next].r0;
            continue;
        }
        xs.clear();
        xs.extend(active.iter().map(|&i| (es[i].x, es[i].dir)));
        // nearly sorted from the row before: insertion sort
        for a in 1..xs.len() {
            let mut b = a;
            while b > 0 && xs[b - 1].0 > xs[b].0 {
                xs.swap(b - 1, b);
                b -= 1;
            }
        }
        let mut wind = 0;
        let mut i = 0;
        while i < xs.len() {
            let before = if evenodd { wind & 1 != 0 } else { wind != 0 };
            wind += if evenodd { 1 } else { xs[i].1 };
            let after = if evenodd { wind & 1 != 0 } else { wind != 0 };
            if !before && after {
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
                // pixels whose centres are in [xa, xb)
                let p0 = ((xa - ONE / 2 + ONE - 1).div_euclid(ONE)).max(0) as i32;
                let p1 = ((xb - ONE / 2 + ONE - 1).div_euclid(ONE)).min(w as i64) as i32;
                if p0 < p1 {
                    f(r, p0, p1);
                }
            }
            i += 1;
        }
        for &i in &active {
            es[i].x += es[i].k;
        }
        r += 1;
    }
}

pub fn poly_spans(polys: &[Vec<Pt>], evenodd: bool, w: i32, h: i32) -> Vec<(i32, i32, i32)> {
    let mut v = Vec::new();
    fill_polys(polys, evenodd, w, h, |y, a, b| v.push((y, a, b)));
    v
}

fn area(p: &[Pt]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1)
        .sum::<f64>()
        / 2.0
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
        if p.last()
            .is_none_or(|l: &Pt| (l.0 - q.0).abs() > 1e-9 || (l.1 - q.1).abs() > 1e-9)
        {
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
            out.push(vec![
                (x - hw, y - hw),
                (x + hw, y - hw),
                (x + hw, y + hw),
                (x - hw, y + hw),
            ]);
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
        let (i1, i2) = if closed {
            ((k + n - 1) % n, k)
        } else {
            (k, k + 1)
        };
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
