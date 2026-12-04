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
        Face { f, em_to_scale }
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
