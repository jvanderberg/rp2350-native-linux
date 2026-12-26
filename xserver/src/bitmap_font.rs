// SPDX-License-Identifier: MIT
//! Packed 1-bit bitmap font strikes (fonts/glass-bitmaps.bin, built by
//! tools/pack-bitmap-fonts.py) for paletted glass displays where text is
//! not anti-aliased. Read directly from static .rodata with no heap use.

const DATA: &[u8] = include_bytes!("../../fonts/glass-bitmaps.bin");

const FAM_FIXED: u8 = 0;
pub const FAM_SANS: u8 = 1;
pub const FAM_SERIF: u8 = 2;
pub const FAM_COURIER: u8 = 3;

const FLAG_BOLD: u8 = 1;
const FLAG_FIXED_CELL: u8 = 2;

const HEADER_LEN: usize = 8;
const STRIKE_LEN: usize = 20;

#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub family: u8,
    pub flags: u8,
    pub px: u8,
    pub cell_w: u8,
    pub ascent: u8,
    pub descent: u8,
    pub n_glyphs: u16,
    cp_off: usize,
    meta_off: usize,
    data_off: usize,
}

impl Strike {
    #[inline]
    pub fn bold(self) -> bool {
        self.flags & FLAG_BOLD != 0
    }

    #[inline]
    pub fn fixed_cell(self) -> bool {
        self.flags & FLAG_FIXED_CELL != 0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub xmin: i32,
    pub ymin: i32,
    pub w: i32,
    pub h: i32,
    pub adv: i32,
    bits: &'static [u8],
}

impl Glyph {
    /// True if pixel (col, row) is set (row 0 is the top of the glyph box).
    #[inline]
    pub fn bit(&self, r: i32, c: i32) -> bool {
        let idx = (r * self.w + c) as usize;
        self.bits[idx >> 3] & (0x80 >> (idx & 7)) != 0
    }
}

pub struct Pack {
    strikes: Vec<Strike>,
}

fn u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

impl Pack {
    pub fn load() -> Pack {
        assert!(
            DATA.len() >= HEADER_LEN && &DATA[0..4] == b"CXBF" && DATA[4] == 1,
            "bad glass-bitmaps.bin"
        );
        let n = DATA[5] as usize;
        assert!(DATA.len() >= HEADER_LEN + n * STRIKE_LEN);
        let mut strikes = Vec::with_capacity(n);
        for i in 0..n {
            let o = HEADER_LEN + i * STRIKE_LEN;
            strikes.push(Strike {
                family: DATA[o],
                flags: DATA[o + 1],
                px: DATA[o + 2],
                cell_w: DATA[o + 3],
                ascent: DATA[o + 4],
                descent: DATA[o + 5],
                n_glyphs: u16_le(DATA, o + 6),
                cp_off: u32_le(DATA, o + 8) as usize,
                meta_off: u32_le(DATA, o + 12) as usize,
                data_off: u32_le(DATA, o + 16) as usize,
            });
        }
        Pack { strikes }
    }

    #[inline]
    pub fn strike(&self, idx: u8) -> Strike {
        self.strikes[idx as usize]
    }

    /// Enclosing `(min_lb, max_rb, max_asc, max_desc)` across all glyphs in
    /// strike `idx` (and its regular fallback, if bold).
    pub fn strike_bounds(&self, idx: u8) -> (i32, i32, i32, i32) {
        let s = self.strikes[idx as usize];
        let mut min_lb = 0i32;
        let mut max_rb = s.cell_w as i32;
        let mut max_asc = s.ascent as i32;
        let mut max_desc = s.descent as i32;
        let mut scan = |st: Strike| {
            for i in 0..st.n_glyphs as usize {
                let g = self.glyph_at(st, i);
                if g.w > 0 && g.h > 0 {
                    min_lb = min_lb.min(g.xmin);
                    max_rb = max_rb.max(g.xmin + g.w);
                    max_asc = max_asc.max(g.ymin + g.h);
                    max_desc = max_desc.max(-g.ymin);
                }
            }
        };
        scan(s);
        if s.bold() {
            if let Some(&reg) = self
                .strikes
                .iter()
                .find(|o| !o.bold() && o.family == s.family && o.px == s.px && o.cell_w == s.cell_w)
            {
                scan(reg);
            }
        }
        (min_lb, max_rb, max_asc, max_desc)
    }

    /// Pick a bitmap strike for a character-cell (`misc-fixed`) request.
    /// Exact `(cell_w, px)` match; if bold isn't present, falls back to the
    /// regular strike of the same cell size.
    pub fn pick_fixed_cell(&self, cell_w: i32, px: i32, bold: bool) -> Option<u8> {
        let mut fallback = None;
        for (i, s) in self.strikes.iter().enumerate() {
            if s.family == FAM_FIXED
                && s.fixed_cell()
                && s.cell_w as i32 == cell_w
                && s.px as i32 == px
            {
                if s.bold() == bold {
                    return Some(i as u8);
                }
                if !s.bold() {
                    fallback = Some(i as u8);
                }
            }
        }
        fallback
    }

    /// Pick a bitmap strike for a monospace (`spacing == 'm'`) sans font
    /// (`lucidatypewriter`, `dejavu sans mono`) from `misc-fixed`.
    /// Prefers exact `px` (normal width: 7x13 over 6x13 at 13 px), else within 1 px.
    pub fn pick_fixed_mono(&self, px: i32, bold: bool) -> Option<u8> {
        let mut best: Option<(i32, i32, u8)> = None; // (dist, penalty, idx)
        for (i, s) in self.strikes.iter().enumerate() {
            if s.family != FAM_FIXED || !s.fixed_cell() {
                continue;
            }
            let diff = s.px as i32 - px;
            let dist = diff.abs();
            if dist > 1 {
                continue;
            }
            // Prefer exact px, then <= px, exact bold, and normal width (7x13 over 6x13/8x13)
            let w_pen = if s.px == 13 {
                match s.cell_w {
                    7 => 0,
                    6 => 1,
                    _ => 2,
                }
            } else {
                0
            };
            let pen =
                (if diff > 0 { 8 } else { 0 }) + (if s.bold() != bold { 4 } else { 0 }) + w_pen;
            if best.is_none_or(|(bd, bp, _)| (dist, pen) < (bd, bp)) {
                best = Some((dist, pen, i as u8));
            }
        }
        best.map(|(_, _, i)| i)
    }

    /// Pick a bitmap strike for Sans, Serif or Courier at pixel size `px`.
    /// Matches exact `px` first, else nearest within 1 px (preferring <= px).
    pub fn pick_family(&self, family: u8, px: i32, bold: bool) -> Option<u8> {
        let mut best: Option<(i32, i32, u8)> = None;
        for (i, s) in self.strikes.iter().enumerate() {
            if s.family != family || s.bold() != bold {
                continue;
            }
            let diff = s.px as i32 - px;
            let dist = diff.abs();
            if dist > 1 {
                continue;
            }
            let pen = if diff > 0 { 1 } else { 0 };
            if best.is_none_or(|(bd, bp, _)| (dist, pen) < (bd, bp)) {
                best = Some((dist, pen, i as u8));
            }
        }
        best.map(|(_, _, i)| i)
    }

    /// Look up Unicode character `c` in strike `idx`. If `idx` is bold and
    /// doesn't contain `c` (e.g. box-drawing in `7x13B`), falls back to the
    /// matching regular strike of the same family, pixel size and cell width.
    pub fn glyph_with_fallback(&self, idx: u8, c: char) -> Option<Glyph> {
        let cp = u16::try_from(c as u32).ok()?;
        let s = self.strikes[idx as usize];
        if let Some(g) = self.lookup(s, cp) {
            return Some(g);
        }
        if s.bold() {
            for &other in &self.strikes {
                if !other.bold()
                    && other.family == s.family
                    && other.px == s.px
                    && other.cell_w == s.cell_w
                {
                    return self.lookup(other, cp);
                }
            }
        }
        None
    }

    fn lookup(&self, s: Strike, cp: u16) -> Option<Glyph> {
        let n = s.n_glyphs as usize;
        let (mut lo, mut hi) = (0usize, n);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let v = u16_le(DATA, s.cp_off + mid * 2);
            if v < cp {
                lo = mid + 1;
            } else if v > cp {
                hi = mid;
            } else {
                return Some(self.glyph_at(s, mid));
            }
        }
        None
    }

    fn glyph_at(&self, s: Strike, i: usize) -> Glyph {
        if s.fixed_cell() {
            let w = s.cell_w as i32;
            let h = s.ascent as i32 + s.descent as i32;
            let stride = ((w * h) as usize).div_ceil(8);
            let off = s.data_off + i * stride;
            return Glyph {
                xmin: 0,
                ymin: -(s.descent as i32),
                w,
                h,
                adv: w,
                bits: &DATA[off..off + stride],
            };
        }
        let mo = s.meta_off + i * 7;
        let rel = u16_le(DATA, mo) as usize;
        let xmin = DATA[mo + 2] as i8 as i32;
        let ymin = DATA[mo + 3] as i8 as i32;
        let w = DATA[mo + 4] as i32;
        let h = DATA[mo + 5] as i32;
        let adv = DATA[mo + 6] as i32;
        let len = ((w * h) as usize).div_ceil(8);
        let off = s.data_off + rel;
        Glyph {
            xmin,
            ymin,
            w,
            h,
            adv,
            bits: &DATA[off..off + len],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_finds_classic_strikes() {
        let p = Pack::load();
        let f6 = p.pick_fixed_cell(6, 13, false).expect("6x13");
        assert_eq!(p.strike(f6).ascent, 11);
        assert_eq!(p.strike(f6).descent, 2);
        let g = p.glyph_with_fallback(f6, 'A').expect("A in 6x13");
        assert_eq!((g.w, g.h, g.adv), (6, 13, 6));

        // Bold 7x13B falls back to 7x13 for box drawing
        let f7b = p.pick_fixed_cell(7, 13, true).expect("7x13B");
        assert!(p.glyph_with_fallback(f7b, '\u{2500}').is_some());

        // Helvetica 12, 17, 25 (-> 24)
        let h12 = p.pick_family(FAM_SANS, 12, false).expect("helvR12");
        assert_eq!(p.strike(h12).px, 12);
        let h17 = p.pick_family(FAM_SANS, 17, true).expect("helvB17");
        assert_eq!(p.strike(h17).px, 17);
        let h25 = p.pick_family(FAM_SANS, 25, true).expect("helvB25 -> 24");
        assert_eq!(p.strike(h25).px, 24);
        assert!(p.pick_family(FAM_SANS, 36, false).is_none());

        // Courier 12 & Times 12
        assert!(p.pick_family(FAM_COURIER, 12, false).is_some());
        assert!(p.pick_family(FAM_SERIF, 12, false).is_some());

        // LucidaTypewriter 12 -> 6x12
        let m12 = p.pick_fixed_mono(12, false).expect("mono 12");
        assert_eq!((p.strike(m12).cell_w, p.strike(m12).px), (6, 12));

        // Verify every strike's codepoints are strictly sorted and every glyph decodes in bounds
        for s in &p.strikes {
            let mut prev = None;
            for i in 0..s.n_glyphs as usize {
                let cp = u16_le(DATA, s.cp_off + i * 2);
                if let Some(p_cp) = prev {
                    assert!(cp > p_cp, "unsorted codepoints in strike {:?}", s);
                }
                prev = Some(cp);
                let g = p.glyph_at(*s, i);
                if g.w > 0 && g.h > 0 {
                    let _ = g.bit(0, 0);
                    let _ = g.bit(g.h - 1, g.w - 1);
                }
            }
        }
    }
}
