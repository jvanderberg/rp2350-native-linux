// SPDX-License-Identifier: MIT
//! A TrueType face read in place (ab_glyph): nothing is decoded until a
//! glyph is asked for, where fontdue decodes every glyph up front (7 MB
//! for the board's four faces; the board's process has 4 MiB in all).
//! The calls are the few fontdue ones font.rs uses, in fontdue's terms:
//! sizes are pixels per em, and a glyph's box has its bottom-left corner
//! at (xmin, ymin) from the origin, y up.

use ab_glyph::{point, Font as _, FontRef, PxScale, ScaleFont as _};

pub struct Face {
    f: FontRef<'static>,
    /// font units to pixels-per-em: ab_glyph scales by the height
    em_to_scale: f32,
    /// Worst-case centered glyph box `(min_cx, max_cx, min_y, max_y)` in ems
    /// across all glyphs in the face (for `QueryFont` monospace envelopes).
    centered_em: (f32, f32, f32, f32),
}

pub struct Metrics {
    pub xmin: i32,
    pub ymin: i32,
    pub width: usize,
    pub height: usize,
    pub advance_width: f32,
}

pub struct LineMetrics {
    pub ascent: f32,
    pub descent: f32,
}

impl Face {
    pub fn new(data: &'static [u8]) -> Face {
        let f = FontRef::try_from_slice(data).expect("embedded font");
        let upem = f.units_per_em().unwrap_or(2048.0);
        let em_to_scale = f.height_unscaled() / upem;
        let centered_em = ttf_centered_em(data, upem);
        Face {
            f,
            em_to_scale,
            centered_em,
        }
    }

    /// Enclosing `(min_lb, max_rb, max_asc, max_desc)` for any glyph of this
    /// face rendered at `px` and centered in a `cell_w`-pixel cell.
    pub fn centered_bounds(&self, px: f32, cell_w: i32) -> (i32, i32, i32, i32) {
        let (min_cx, max_cx, min_y, max_y) = self.centered_em;
        let half = cell_w as f32 * 0.5;
        let lb = (half + min_cx * px).floor() as i32 - 1;
        let rb = (half + max_cx * px).ceil() as i32 + 1;
        let asc = (max_y * px).ceil() as i32 + 1;
        let desc = ((-min_y) * px).ceil() as i32 + 1;
        (lb, rb, asc, desc)
    }

    #[cfg(test)]
    pub fn codepoints(&self) -> Vec<char> {
        self.f.codepoint_ids().map(|(_, c)| c).collect()
    }

    fn scale(&self, px: f32) -> PxScale {
        PxScale::from(px * self.em_to_scale)
    }

    pub fn lookup_glyph_index(&self, c: char) -> u16 {
        self.f.glyph_id(c).0
    }

    pub fn horizontal_line_metrics(&self, px: f32) -> Option<LineMetrics> {
        let s = self.f.as_scaled(self.scale(px));
        Some(LineMetrics {
            ascent: s.ascent(),
            descent: s.descent(),
        })
    }

    pub fn metrics(&self, c: char, px: f32) -> Metrics {
        self.rasterize_with(c, px, false).0
    }

    /// The glyph's coverage, 0-255, `width` x `height` from the top row.
    pub fn rasterize(&self, c: char, px: f32) -> (Metrics, Vec<u8>) {
        self.rasterize_with(c, px, true)
    }

    fn rasterize_with(&self, c: char, px: f32, draw: bool) -> (Metrics, Vec<u8>) {
        let scale = self.scale(px);
        let id = self.f.glyph_id(c);
        let adv = self.f.as_scaled(scale).h_advance(id);
        let g = id.with_scale_and_position(scale, point(0.0, 0.0));
        let Some(o) = self.f.outline_glyph(g) else {
            return (
                Metrics {
                    xmin: 0,
                    ymin: 0,
                    width: 0,
                    height: 0,
                    advance_width: adv,
                },
                Vec::new(),
            );
        };
        // pixel bounds, y down from the baseline
        let b = o.px_bounds();
        let (w, h) = ((b.max.x - b.min.x) as usize, (b.max.y - b.min.y) as usize);
        let m = Metrics {
            xmin: b.min.x as i32,
            ymin: -(b.max.y as i32),
            width: w,
            height: h,
            advance_width: adv,
        };
        let mut a = Vec::new();
        if draw {
            a = vec![0u8; w * h];
            o.draw(|x, y, v| {
                if let Some(p) = a.get_mut(y as usize * w + x as usize) {
                    *p = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
            });
        }
        (m, a)
    }
}

/// Scan TrueType `glyf` + `hmtx` headers (plain integers, no outline decoding)
/// to find worst-case centered `(min_cx, max_cx, min_y, max_y)` in ems.
fn ttf_centered_em(b: &[u8], upem: f32) -> (f32, f32, f32, f32) {
    let u16be = |o: usize| u16::from_be_bytes([b[o], b[o + 1]]);
    let i16be = |o: usize| i16::from_be_bytes([b[o], b[o + 1]]);
    let u32be = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);

    if b.len() < 12 {
        return (-1.0, 1.0, -0.5, 1.0);
    }
    let nt = u16be(4) as usize;
    let table = |tag: &[u8; 4]| -> Option<usize> {
        for i in 0..nt {
            let o = 12 + i * 16;
            if o + 16 <= b.len() && &b[o..o + 4] == tag {
                return Some(u32be(o + 8) as usize);
            }
        }
        None
    };
    let (Some(head), Some(maxp), Some(hhea), Some(loca), Some(glyf), Some(hmtx)) = (
        table(b"head"),
        table(b"maxp"),
        table(b"hhea"),
        table(b"loca"),
        table(b"glyf"),
        table(b"hmtx"),
    ) else {
        return (-1.0, 1.0, -0.5, 1.0);
    };
    let loca_fmt = i16be(head + 50);
    let ng = u16be(maxp + 4) as usize;
    let nhm = (u16be(hhea + 34) as usize).max(1);
    let last_adv = u16be(hmtx + (nhm - 1) * 4) as i32;
    let g_off = |i: usize| -> usize {
        if loca_fmt == 0 {
            u16be(loca + i * 2) as usize * 2
        } else {
            u32be(loca + i * 4) as usize
        }
    };
    let (mut min_cx2, mut max_cx2, mut min_y, mut max_y) = (0i32, 0i32, 0i32, 0i32);
    for i in 0..ng {
        let a = g_off(i);
        let next = g_off(i + 1);
        if a >= next || glyf + a + 10 > b.len() {
            continue;
        }
        let adv = if i < nhm {
            u16be(hmtx + i * 4) as i32
        } else {
            last_adv
        };
        let x0 = i16be(glyf + a + 2) as i32;
        let y0 = i16be(glyf + a + 4) as i32;
        let x1 = i16be(glyf + a + 6) as i32;
        let y1 = i16be(glyf + a + 8) as i32;
        min_cx2 = min_cx2.min(2 * x0 - adv);
        max_cx2 = max_cx2.max(2 * x1 - adv);
        min_y = min_y.min(y0);
        max_y = max_y.max(y1);
    }
    (
        min_cx2 as f32 * 0.5 / upem,
        max_cx2 as f32 * 0.5 / upem,
        min_y as f32 / upem,
        max_y as f32 / upem,
    )
}
