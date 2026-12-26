// SPDX-License-Identifier: MIT
//! Core fonts. Offers the usual XLFD names (misc-fixed, helvetica, times,
//! courier, lucida, DejaVu ...). On paletted glass screens (depth 2 or 4,
//! where anti-aliasing isn't available), small and medium sizes use packed
//! 1-bit bitmap strikes (misc-fixed, Adobe Helvetica/Times/Courier from
//! fonts/glass-bitmaps.bin), falling back to the embedded DejaVu TrueType
//! faces for large sizes or missing glyphs. On depth 24 TrueColor, every
//! glyph is anti-aliased from DejaVu.

use crate::bitmap_font::{self, FAM_COURIER, FAM_SANS, FAM_SERIF};
use crate::draw::DEFAULT_FONT;
use crate::proto::*;
use crate::raster::{Paint, Src};
use crate::server::{latin1, need, Server};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The board has four faces (the subset DejaVu of ../fonts): the
/// obliques are drawn upright and the serifs as sans.
const SANS_R: &[u8] = include_bytes!("../../fonts/DejaVuSans.ttf");
const SANS_B: &[u8] = include_bytes!("../../fonts/DejaVuSans-Bold.ttf");
const MONO_R: &[u8] = include_bytes!("../../fonts/DejaVuSansMono.ttf");
const MONO_B: &[u8] = include_bytes!("../../fonts/DejaVuSansMono-Bold.ttf");
const FACES: [&[u8]; 4] = [SANS_R, SANS_B, MONO_R, MONO_B];
/// Each of the twelve faces the names use (sans, mono and serif; regular,
/// bold, oblique, bold oblique) as one of the four parsed.
const FACE_OF: [usize; 12] = [0, 1, 0, 1, 2, 3, 2, 3, 0, 1, 0, 1];

const SANS: u8 = 0;
const MONO: u8 = 4;
const SERIF: u8 = 8;

/// family: (foundry, family, glass_add_style, faces, spacing, slant letter)
const FAMILIES: [(&str, &str, &str, u8, char, char); 12] = [
    ("misc", "fixed", "", MONO, 'c', 'o'),
    ("adobe", "helvetica", "", SANS, 'p', 'o'),
    ("adobe", "times", "", SERIF, 'p', 'i'),
    ("adobe", "new century schoolbook", "", SERIF, 'p', 'i'),
    ("adobe", "courier", "", MONO, 'm', 'o'),
    ("b&h", "lucida", "sans", SANS, 'p', 'i'),
    ("b&h", "lucidabright", "", SERIF, 'p', 'i'),
    ("b&h", "lucidatypewriter", "sans", MONO, 'm', 'o'),
    ("bitstream", "charter", "", SERIF, 'p', 'i'),
    ("misc", "dejavu sans", "", SANS, 'p', 'o'),
    ("misc", "dejavu sans mono", "", MONO, 'm', 'o'),
    ("misc", "dejavu serif", "", SERIF, 'p', 'i'),
];

/// the classic aliases of misc-fixed: name, width, height, bold
const CELL_ALIASES: [(&str, i32, i32, bool); 20] = [
    ("5x7", 5, 7, false),
    ("5x8", 5, 8, false),
    ("6x9", 6, 9, false),
    ("6x10", 6, 10, false),
    ("6x12", 6, 12, false),
    ("6x13", 6, 13, false),
    ("6x13bold", 6, 13, true),
    ("7x13", 7, 13, false),
    ("7x13bold", 7, 13, true),
    ("7x14", 7, 14, false),
    ("7x14bold", 7, 14, true),
    ("8x13", 8, 13, false),
    ("8x13bold", 8, 13, true),
    ("8x16", 8, 16, false),
    ("9x15", 9, 15, false),
    ("9x15bold", 9, 15, true),
    ("9x18", 9, 18, false),
    ("9x18bold", 9, 18, true),
    ("10x20", 10, 20, false),
    ("12x24", 12, 24, false),
];

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub face: u8,
    pub spacing: char,
    pub cell_w: i32, // monospaced: every character this wide
    pub ascent: i32,
    pub descent: i32,
    pub em: f32, // the size the face is drawn at, in X pixels
    pub unicode: bool,
    pub symbol: bool,    // Adobe's Symbol encoding (adobe-fontspecific)
    pub bmp: Option<u8>, // 1-bit bitmap strike for paletted glass displays
}

/// Adobe's Symbol encoding from 0x20, in Unicode (0: no character). Its
/// own private-use pieces are given their nearest standard characters.
const SYMBOL: [u16; 224] = [
    0x0020, 0x0021, 0x2200, 0x0023, 0x2203, 0x0025, 0x0026, 0x220B, 0x0028, 0x0029, 0x2217, 0x002B,
    0x002C, 0x2212, 0x002E, 0x002F, 0x0030, 0x0031, 0x0032, 0x0033, 0x0034, 0x0035, 0x0036, 0x0037,
    0x0038, 0x0039, 0x003A, 0x003B, 0x003C, 0x003D, 0x003E, 0x003F, 0x2245, 0x0391, 0x0392, 0x03A7,
    0x0394, 0x0395, 0x03A6, 0x0393, 0x0397, 0x0399, 0x03D1, 0x039A, 0x039B, 0x039C, 0x039D, 0x039F,
    0x03A0, 0x0398, 0x03A1, 0x03A3, 0x03A4, 0x03A5, 0x03C2, 0x03A9, 0x039E, 0x03A8, 0x0396, 0x005B,
    0x2234, 0x005D, 0x22A5, 0x005F, 0x203E, 0x03B1, 0x03B2, 0x03C7, 0x03B4, 0x03B5, 0x03C6, 0x03B3,
    0x03B7, 0x03B9, 0x03D5, 0x03BA, 0x03BB, 0x03BC, 0x03BD, 0x03BF, 0x03C0, 0x03B8, 0x03C1, 0x03C3,
    0x03C4, 0x03C5, 0x03D6, 0x03C9, 0x03BE, 0x03C8, 0x03B6, 0x007B, 0x007C, 0x007D, 0x223C, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0x20AC, 0x03D2, 0x2032, 0x2264, 0x2044, 0x221E, 0x0192, 0x2663, 0x2666, 0x2665, 0x2660, 0x2194,
    0x2190, 0x2191, 0x2192, 0x2193, 0x00B0, 0x00B1, 0x2033, 0x2265, 0x00D7, 0x221D, 0x2202, 0x2022,
    0x00F7, 0x2260, 0x2261, 0x2248, 0x2026, 0x23D0, 0x23AF, 0x21B5, 0x2135, 0x2111, 0x211C, 0x2118,
    0x2297, 0x2295, 0x2205, 0x2229, 0x222A, 0x2283, 0x2287, 0x2284, 0x2282, 0x2286, 0x2208, 0x2209,
    0x2220, 0x2207, 0x00AE, 0x00A9, 0x2122, 0x220F, 0x221A, 0x22C5, 0x00AC, 0x2227, 0x2228, 0x21D4,
    0x21D0, 0x21D1, 0x21D2, 0x21D3, 0x25CA, 0x27E8, 0x00AE, 0x00A9, 0x2122, 0x2211, 0x239B, 0x239C,
    0x239D, 0x23A1, 0x23A2, 0x23A3, 0x23A7, 0x23A8, 0x23A9, 0x23AA, 0, 0x27E9, 0x222B, 0x2320,
    0x23AE, 0x2321, 0x239E, 0x239F, 0x23A0, 0x23A4, 0x23A5, 0x23A6, 0x23AB, 0x23AC, 0x23AD, 0,
];

/// The character a font's code stands for.
fn char_of(s: &Spec, code: u32) -> Option<char> {
    if !s.symbol {
        return char::from_u32(code);
    }
    let u = *SYMBOL.get(code.checked_sub(0x20)? as usize)?;
    if u == 0 {
        None
    } else {
        char::from_u32(u as u32)
    }
}

#[derive(Clone, Copy, Default)]
pub struct CharInfo {
    pub lb: i16,
    pub rb: i16,
    pub w: i16,
    pub asc: i16,
    pub desc: i16,
}

pub struct Font {
    pub name: String,
    pub spec: Option<Spec>, // None: the cursor font
    metrics: RefCell<HashMap<u32, Option<CharInfo>>>,
}

/// Text's coverage: its box in device pixels (x, y, w, h) and a byte of
/// coverage for each of its pixels.
type Coverage = (i32, i32, i32, i32, Vec<u8>);

struct Bitmap {
    xmin: i32,
    ymin: i32,
    w: i32,
    h: i32,
    /// the advance, in device pixels (a monospaced glyph is centred by it)
    adv: f32,
    a: Vec<u8>,
}

/// The glyph cache's most, in coverage bytes: past it the cache starts
/// again (the board's server has a few hundred KiB for everything).
const GLYPHS_MAX: usize = 96 * 1024;

pub struct Catalog {
    faces: Vec<crate::face::Face>,
    bitmaps: bitmap_font::Pack,
    use_bitmaps: bool,
    glyphs: RefCell<HashMap<(u8, u32, u32), Rc<Bitmap>>>,
    glyph_bytes: std::cell::Cell<usize>,
}

fn pt10(px: i32, res: i32) -> i32 {
    ((px * 72 * 10) as f32 / res as f32 / 10.0).round() as i32 * 10
}

impl Catalog {
    pub fn new() -> Catalog {
        Self::with_bitmaps(crate::visual::get().indexed())
    }

    fn with_bitmaps(use_bitmaps: bool) -> Catalog {
        let faces = FACES.iter().map(|b| crate::face::Face::new(b)).collect();
        Catalog {
            faces,
            bitmaps: bitmap_font::Pack::load(),
            use_bitmaps,
            glyphs: RefCell::new(HashMap::new()),
            glyph_bytes: std::cell::Cell::new(0),
        }
    }

    fn mono_cell(&self, face: u8, w: i32, h: i32) -> (f32, i32, i32) {
        // the largest size whose advance and height fit the cell
        let f = &self.faces[FACE_OF[face as usize]];
        let adv = f.metrics('M', 100.0).advance_width / 100.0;
        let lm = f.horizontal_line_metrics(100.0).unwrap();
        let tall = (lm.ascent - lm.descent) / 100.0;
        let em = (h as f32 / tall).min(w as f32 / adv);
        let desc = h / 5;
        (em, h - desc, desc)
    }

    fn pick_bitmap(
        &self,
        family: &str,
        face: u8,
        px: i32,
        spacing: char,
        cell_w: i32,
    ) -> Option<u8> {
        if !self.use_bitmaps || family == "symbol" {
            return None;
        }
        let bold = face & 1 != 0;
        if spacing == 'c' {
            return self.bitmaps.pick_fixed_cell(cell_w, px, bold);
        }
        if spacing == 'm' {
            return if family == "courier" {
                self.bitmaps.pick_family(FAM_COURIER, px, bold)
            } else {
                self.bitmaps.pick_fixed_mono(px, bold)
            };
        }
        let fam = if face >= SERIF { FAM_SERIF } else { FAM_SANS };
        self.bitmaps.pick_family(fam, px, bold)
    }

    fn spec(
        &self,
        family: &str,
        face: u8,
        px: i32,
        spacing: char,
        cell_w: i32,
        unicode: bool,
    ) -> Spec {
        if let Some(si) = self.pick_bitmap(family, face, px, spacing, cell_w) {
            let st = self.bitmaps.strike(si);
            let cw = if spacing == 'c' {
                cell_w
            } else if spacing == 'm' {
                st.cell_w as i32
            } else {
                0
            };
            let em = if spacing == 'c' {
                (px as f32 * 0.82).min(cw as f32 / 0.6)
            } else {
                px as f32
            };
            return Spec {
                face,
                spacing,
                cell_w: cw,
                ascent: st.ascent as i32,
                descent: st.descent as i32,
                em,
                unicode,
                symbol: false,
                bmp: Some(si),
            };
        }
        if spacing == 'c' {
            let (em, ascent, descent) = self.mono_cell(face, cell_w, px);
            return Spec {
                face,
                spacing,
                cell_w,
                ascent,
                descent,
                em,
                unicode,
                symbol: false,
                bmp: None,
            };
        }
        let f = &self.faces[FACE_OF[face as usize]];
        let lm = f.horizontal_line_metrics(px as f32).unwrap();
        let cell_w = if spacing == 'm' {
            f.metrics('M', px as f32).advance_width.round() as i32
        } else {
            0
        };
        Spec {
            face,
            spacing,
            cell_w,
            ascent: lm.ascent.round() as i32,
            descent: (-lm.descent).round() as i32,
            em: px as f32,
            unicode,
            symbol: false,
            bmp: None,
        }
    }

    /// Every font name there is, and a way to its spec, to f until f
    /// returns false. Made each time rather than kept: there are some
    /// 7,000, and the board's process has 4 MiB in all. A spec is made only
    /// when asked for: it measures the face, in soft floats on the board,
    /// which for every name took 1.4 s a lookup.
    ///
    /// `lit` is what every name wanted starts with (a pattern up to its
    /// first wildcard, lower case): families that can't start so are
    /// passed over without making their names.
    fn each_name(&self, lit: &str, f: &mut dyn FnMut(&str, &dyn Fn() -> Spec) -> bool) {
        let could = |head: &str| {
            let n = lit.len().min(head.len());
            lit.as_bytes()[..n] == head.as_bytes()[..n]
        };
        let mut sizes: Vec<i32> = (6..=40).collect();
        sizes.extend([48, 56, 64, 72]);
        let mut go = true;
        let mut add = |n: String, s: &dyn Fn() -> Spec| {
            if go {
                go = f(&n, s);
            }
        };
        for enc in ["iso8859-1", "iso10646-1"] {
            let uni = enc != "iso8859-1";
            for &(foundry, family, glass_add_style, base, spacing, slant) in FAMILIES.iter().skip(1)
            {
                if !could(&format!("-{foundry}-{family}-")) {
                    continue;
                }
                let styles: &[&str] = if self.use_bitmaps && !glass_add_style.is_empty() {
                    &["", glass_add_style]
                } else {
                    &[""]
                };
                for &px in &sizes {
                    for bold in [false, true] {
                        for sl in [false, true] {
                            let face = base + bold as u8 + 2 * sl as u8;
                            let spec = || self.spec(family, face, px, spacing, 0, uni);
                            let avg = if spacing == 'm' {
                                // spec's cell_w
                                if let Some(si) = self.pick_bitmap(family, face, px, spacing, 0) {
                                    self.bitmaps.strike(si).cell_w as i32 * 10
                                } else {
                                    self.faces[FACE_OF[face as usize]]
                                        .metrics('M', px as f32)
                                        .advance_width
                                        .round() as i32
                                        * 10
                                }
                            } else {
                                (px as f32 * 0.55).round() as i32 * 10
                            };
                            let wt = if bold { "bold" } else { "medium" };
                            let s = if sl { slant } else { 'r' };
                            for &add_style in styles {
                                for res in [75, 100] {
                                    add(
                                        format!("-{foundry}-{family}-{wt}-{s}-normal-{add_style}-{px}-{}-{res}-{res}-{spacing}-{avg}-{enc}", pt10(px, res)),
                                        &spec,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            // misc-fixed: character cells, normal and semicondensed widths
            if !could("-misc-fixed-") {
                continue;
            }
            for &(name, w, h, _) in CELL_ALIASES.iter() {
                let sw = if name.starts_with("6x13") {
                    "semicondensed"
                } else {
                    "normal"
                };
                for bold in [false, true] {
                    let spec = || self.spec("fixed", MONO + bold as u8, h, 'c', w, uni);
                    let wt = if bold { "bold" } else { "medium" };
                    add(
                        format!(
                            "-misc-fixed-{wt}-r-{sw}--{h}-{}-75-75-c-{}-{enc}",
                            pt10(h, 75),
                            w * 10
                        ),
                        &spec,
                    );
                }
            }
            for &px in &sizes {
                for (sw, k) in [("normal", 0.54), ("semicondensed", 0.46)] {
                    let w = ((px as f32 * k).round() as i32).max(3);
                    for bold in [false, true] {
                        let spec = || self.spec("fixed", MONO + bold as u8, px, 'c', w, uni);
                        let wt = if bold { "bold" } else { "medium" };
                        add(
                            format!(
                                "-misc-fixed-{wt}-r-{sw}--{px}-{}-75-75-c-{}-{enc}",
                                pt10(px, 75),
                                w * 10
                            ),
                            &spec,
                        );
                    }
                }
            }
        }
        // Symbol: Greek and mathematics (xcalc's keys), from DejaVu Sans
        if !could("-adobe-symbol-") {
            return;
        }
        for &px in &sizes {
            let spec = || Spec {
                symbol: true,
                ..self.spec("symbol", SANS, px, 'p', 0, false)
            };
            let avg = (px as f32 * 0.55).round() as i32 * 10;
            for res in [75, 100] {
                add(format!("-adobe-symbol-medium-r-normal--{px}-{}-{res}-{res}-p-{avg}-adobe-fontspecific", pt10(px, res)), &spec);
            }
        }
    }

    fn alias(&self, name: &str) -> Option<String> {
        let n = name.to_ascii_lowercase();
        if n == "fixed" {
            return Some("-misc-fixed-medium-r-semicondensed--13-120-75-75-c-60-iso8859-1".into());
        }
        if n == "variable" {
            return Some("-adobe-helvetica-bold-r-normal--12-120-75-75-p-70-iso8859-1".into());
        }
        let &(an, w, h, bold) = CELL_ALIASES.iter().find(|a| a.0 == n)?;
        let sw = if an.starts_with("6x13") {
            "semicondensed"
        } else {
            "normal"
        };
        let wt = if bold { "bold" } else { "medium" };
        Some(format!(
            "-misc-fixed-{wt}-r-{sw}--{h}-{}-75-75-c-{}-iso8859-1",
            pt10(h, 75),
            w * 10
        ))
    }

    /// Names matching an XLFD pattern (* and ?, any case), at most max.
    pub fn list(&self, pattern: &str, max: usize) -> Vec<String> {
        let p = pattern.to_ascii_lowercase();
        let mut out = Vec::new();
        for a in ["fixed", "variable", "cursor", "nil2"]
            .iter()
            .chain(CELL_ALIASES.iter().map(|a| &a.0))
        {
            if out.len() < max && glob(p.as_bytes(), a.as_bytes()) {
                out.push(a.to_string());
            }
        }
        let mut seen = HashSet::new();
        self.each_name(literal(&p), &mut |n, _| {
            if out.len() < max && glob(p.as_bytes(), n.as_bytes()) && seen.insert(n.to_string()) {
                out.push(n.to_string());
            }
            out.len() < max
        });
        out
    }

    pub fn open(&self, name: &str) -> Option<Font> {
        let lower = name.to_ascii_lowercase();
        if lower == "cursor" {
            return Some(Font {
                name: "cursor".into(),
                spec: None,
                metrics: RefCell::new(HashMap::new()),
            });
        }
        if lower == "nil2" {
            // xterm's blank pointer: a font of tiny empty cells
            let spec = Spec {
                face: MONO,
                spacing: 'c',
                cell_w: 1,
                ascent: 2,
                descent: 0,
                em: 0.5,
                unicode: false,
                symbol: false,
                bmp: None,
            };
            return Some(Font {
                name: "-misc-nil-medium-r-normal--2-20-75-75-c-10-misc-fontspecific".into(),
                spec: Some(spec),
                metrics: RefCell::new(HashMap::new()),
            });
        }
        let target = self.alias(&lower).unwrap_or(lower);
        let mut found = None;
        self.each_name(literal(&target), &mut |n, s| {
            if glob(target.as_bytes(), n.as_bytes()) {
                found = Some((n.to_string(), s()));
            }
            found.is_none()
        });
        let (n, s) = found?;
        Some(Font {
            name: n,
            spec: Some(s),
            metrics: RefCell::new(HashMap::new()),
        })
    }

    /// The face that has character c, starting with the font's own.
    fn face_for(&self, face: u8, c: char) -> Option<u8> {
        let style = face % 4;
        let order = [face, MONO + style, SANS + style, SERIF + style, MONO, SANS];
        order
            .into_iter()
            .find(|&f| self.faces[FACE_OF[f as usize]].lookup_glyph_index(c) != 0)
    }

    /// True when per-character ink bounds vary across glyphs (proportional
    /// fonts and non-fixed-cell bitmap strikes such as Adobe Courier).
    fn has_variable_bounds(&self, s: &Spec) -> bool {
        s.spacing == 'p'
            || s.bmp
                .is_some_and(|si| !self.bitmaps.strike(si).fixed_cell())
    }

    pub fn info(&self, f: &Font, code: u32) -> Option<CharInfo> {
        let s = f.spec?;
        if let Some(v) = f.metrics.borrow().get(&code) {
            return *v;
        }
        let c = char_of(&s, code)?;
        let v = if !s.unicode && code > 255 {
            None
        } else if let Some(g) = s
            .bmp
            .filter(|&si| !self.bitmaps.strike(si).fixed_cell())
            .and_then(|si| self.bitmaps.glyph_with_fallback(si, c))
        {
            Some(CharInfo {
                lb: g.xmin as i16,
                rb: (g.xmin + g.w) as i16,
                w: if s.spacing == 'p' {
                    g.adv as i16
                } else {
                    s.cell_w as i16
                },
                asc: (g.ymin + g.h) as i16,
                desc: (-g.ymin) as i16,
            })
        } else if !self.has_variable_bounds(&s) {
            Some(CharInfo {
                lb: 0,
                rb: s.cell_w as i16,
                w: s.cell_w as i16,
                asc: s.ascent as i16,
                desc: s.descent as i16,
            })
        } else {
            match self.face_for(s.face, c) {
                Some(face) => {
                    let m = self.faces[FACE_OF[face as usize]].metrics(c, s.em);
                    Some(if s.spacing == 'p' {
                        CharInfo {
                            lb: m.xmin as i16,
                            rb: (m.xmin + m.width as i32) as i16,
                            w: m.advance_width.round() as i16,
                            asc: (m.ymin + m.height as i32) as i16,
                            desc: (-m.ymin) as i16,
                        }
                    } else if m.width == 0 || m.height == 0 {
                        CharInfo {
                            lb: 0,
                            rb: 0,
                            w: s.cell_w as i16,
                            asc: 0,
                            desc: 0,
                        }
                    } else {
                        let off = ((s.cell_w as f32 - m.advance_width) / 2.0).round() as i32;
                        CharInfo {
                            lb: (off + m.xmin) as i16,
                            rb: (off + m.xmin + m.width as i32) as i16,
                            w: s.cell_w as i16,
                            asc: (m.ymin + m.height as i32) as i16,
                            desc: (-m.ymin) as i16,
                        }
                    })
                }
                None if s.spacing != 'p' => Some(CharInfo {
                    lb: 0,
                    rb: 0,
                    w: s.cell_w as i16,
                    asc: 0,
                    desc: 0,
                }),
                None => None,
            }
        };
        f.metrics.borrow_mut().insert(code, v);
        v
    }

    /// X11 QueryTextExtents: `(overall_ascent, overall_descent, overall_width,
    /// overall_left, overall_right)`. On paletted glass displays, accumulates
    /// signed extrema per the X11 protocol; on depth 24 TrueColor, preserves
    /// the original calculation unchanged.
    fn text_extents(&self, f: &Font, text: &[u32]) -> (i32, i32, i32, i32, i32) {
        if !self.use_bitmaps {
            let (mut oa, mut od, mut w, mut l, mut rr) = (0i32, 0i32, 0i32, 0i32, 0i32);
            for (i, &c) in text.iter().enumerate() {
                let ci = self.info(f, c).unwrap_or_default();
                if i == 0 {
                    l = ci.lb as i32;
                }
                oa = oa.max(ci.asc as i32);
                od = od.max(ci.desc as i32);
                rr = rr.max(w + ci.rb as i32);
                w += ci.w as i32;
            }
            return (oa, od, w, l, rr);
        }
        let (mut oa, mut od, mut l, mut rr) = (i32::MIN, i32::MIN, i32::MAX, i32::MIN);
        let mut w = 0i32;
        let mut any = false;
        for &c in text {
            let Some(ci) = self.info(f, c) else {
                continue;
            };
            oa = oa.max(ci.asc as i32);
            od = od.max(ci.desc as i32);
            l = l.min(w + ci.lb as i32);
            rr = rr.max(w + ci.rb as i32);
            w += ci.w as i32;
            any = true;
        }
        if !any {
            return (0, 0, 0, 0, 0);
        }
        (oa, od, w, l, rr)
    }

    /// Enclosing fixed-width bounds for a Unicode monospace bitmap font with
    /// variable glyph overhangs (Adobe Courier `iso10646-1`), so `QueryFont`
    /// keeps full `U+0000..U+FFFF` coverage without a 768 KiB per-char table.
    fn mono_envelope(&self, s: &Spec) -> CharInfo {
        let (mut min_lb, mut max_rb, mut max_asc, mut max_desc) = match s.bmp {
            Some(si) => self.bitmaps.strike_bounds(si),
            None => (0, s.cell_w, s.ascent, s.descent),
        };
        let style = s.face % 4;
        for f in [
            s.face,
            MONO + style,
            SANS + style,
            SERIF + style,
            MONO,
            SANS,
        ] {
            let (lb, rb, asc, desc) =
                self.faces[FACE_OF[f as usize]].centered_bounds(s.em, s.cell_w);
            min_lb = min_lb.min(lb);
            max_rb = max_rb.max(rb);
            max_asc = max_asc.max(asc);
            max_desc = max_desc.max(desc);
        }
        CharInfo {
            lb: min_lb as i16,
            rb: max_rb as i16,
            w: s.cell_w as i16,
            asc: max_asc as i16,
            desc: max_desc as i16,
        }
    }

    fn glyph(&self, face: u8, em: f32, c: char) -> Rc<Bitmap> {
        let key = (face, em.to_bits(), c as u32);
        if let Some(g) = self.glyphs.borrow().get(&key) {
            return g.clone();
        }
        let (m, a) = self.faces[FACE_OF[face as usize]].rasterize(c, em);
        let size = a.len() + 64;
        let g = Rc::new(Bitmap {
            xmin: m.xmin,
            ymin: m.ymin,
            w: m.width as i32,
            h: m.height as i32,
            adv: m.advance_width,
            a,
        });
        let mut glyphs = self.glyphs.borrow_mut();
        if self.glyph_bytes.get() + size > GLYPHS_MAX {
            glyphs.clear();
            glyphs.shrink_to_fit();
            self.glyph_bytes.set(0);
        }
        self.glyph_bytes.set(self.glyph_bytes.get() + size);
        glyphs.insert(key, g.clone());
        g
    }

    /// Lay out code points from pen (x, y) in X pixels; returns the device
    /// coverage box and its coverage, and the pen's end.
    fn coverage(&self, f: &Font, s: i32, x: i32, y: i32, text: &[u32]) -> (Option<Coverage>, i32) {
        enum Piece {
            Bmp(bitmap_font::Glyph),
            Aa(Rc<Bitmap>),
        }
        impl Piece {
            fn wh(&self) -> (i32, i32) {
                match self {
                    Piece::Bmp(g) => (g.w, g.h),
                    Piece::Aa(g) => (g.w, g.h),
                }
            }
        }
        let Some(sp) = f.spec else { return (None, x) };
        let mut pen = x;
        let mut pieces = Vec::new();
        let clip_cell = sp.spacing == 'c'
            || sp
                .bmp
                .is_some_and(|si| self.bitmaps.strike(si).fixed_cell());
        for &code in text {
            let Some(ci) = self.info(f, code) else {
                continue;
            };
            if let Some(c) = char_of(&sp, code) {
                let cell = if clip_cell {
                    Some([
                        pen * s,
                        (y - sp.ascent) * s,
                        (pen + sp.cell_w) * s,
                        (y + sp.descent) * s,
                    ])
                } else {
                    None
                };
                if s == 1 {
                    if let Some(bg) = sp
                        .bmp
                        .and_then(|si| self.bitmaps.glyph_with_fallback(si, c))
                    {
                        if bg.w > 0 && bg.h > 0 {
                            let gx = pen + bg.xmin;
                            let gy = y - (bg.ymin + bg.h);
                            pieces.push((gx, gy, Piece::Bmp(bg), cell));
                        }
                        pen += ci.w as i32;
                        continue;
                    }
                }
                if let Some(face) = self.face_for(sp.face, c) {
                    let em = sp.em * s as f32;
                    let g = self.glyph(face, em, c);
                    // a monospaced glyph sits in the middle of its cell
                    let off = if sp.spacing == 'p' {
                        0.0
                    } else {
                        // the cached glyph's: metrics() would parse the
                        // outline again, in soft floats, every time
                        ((sp.cell_w * s) as f32 - g.adv) / 2.0
                    };
                    let gx = pen * s + off.round() as i32 + g.xmin;
                    let gy = y * s - (g.ymin + g.h);
                    if g.w > 0 && g.h > 0 {
                        pieces.push((gx, gy, Piece::Aa(g), cell));
                    }
                }
            }
            pen += ci.w as i32;
        }
        let clipped = |p: &(i32, i32, Piece, Option<[i32; 4]>)| -> Option<(i32, i32, i32, i32)> {
            let (w, h) = p.2.wh();
            let (mut x0, mut y0, mut x1, mut y1) = (p.0, p.1, p.0 + w, p.1 + h);
            if let Some(cl) = p.3 {
                x0 = x0.max(cl[0]);
                y0 = y0.max(cl[1]);
                x1 = x1.min(cl[2]);
                y1 = y1.min(cl[3]);
            }
            (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
        };
        let mut x0 = i32::MAX;
        let mut y0 = i32::MAX;
        let mut x1 = i32::MIN;
        let mut y1 = i32::MIN;
        for p in &pieces {
            if let Some((a, b, c, d)) = clipped(p) {
                x0 = x0.min(a);
                y0 = y0.min(b);
                x1 = x1.max(c);
                y1 = y1.max(d);
            }
        }
        if x0 >= x1 || y0 >= y1 {
            return (None, pen);
        }
        let (bw, bh) = (x1 - x0, y1 - y0);
        let mut cov = vec![0u8; (bw * bh) as usize];
        for (gx, gy, piece, cell) in pieces {
            match piece {
                Piece::Bmp(bg) => {
                    for r in 0..bg.h {
                        let dy = gy + r;
                        if let Some(cl) = cell {
                            if dy < cl[1] || dy >= cl[3] {
                                continue;
                            }
                        }
                        let row = ((dy - y0) * bw) as usize;
                        for c in 0..bg.w {
                            if !bg.bit(r, c) {
                                continue;
                            }
                            let dx = gx + c;
                            if let Some(cl) = cell {
                                if dx < cl[0] || dx >= cl[2] {
                                    continue;
                                }
                            }
                            cov[row + (dx - x0) as usize] = 255;
                        }
                    }
                }
                Piece::Aa(g) => {
                    for r in 0..g.h {
                        for c in 0..g.w {
                            let (dx, dy) = (gx + c, gy + r);
                            if let Some(cl) = cell {
                                if dx < cl[0] || dx >= cl[2] || dy < cl[1] || dy >= cl[3] {
                                    continue;
                                }
                            }
                            let v = g.a[(r * g.w + c) as usize];
                            let o = ((dy - y0) * bw + (dx - x0)) as usize;
                            cov[o] = cov[o].max(v);
                        }
                    }
                }
            }
        }
        (Some((x0, y0, bw, bh, cov)), pen)
    }

    fn width(&self, f: &Font, text: &[u32]) -> i32 {
        text.iter()
            .filter_map(|&c| self.info(f, c))
            .map(|i| i.w as i32)
            .sum()
    }
}

/// A pattern up to its first wildcard.
fn literal(p: &str) -> &str {
    &p[..p.find(['*', '?']).unwrap_or(p.len())]
}

/// XLFD wildcard matching: * any run, ? one character.
fn glob(p: &[u8], s: &[u8]) -> bool {
    let (mut pi, mut si) = (0, 0);
    let (mut star, mut mark) = (usize::MAX, 0);
    while si < s.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star = pi;
            mark = si;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            si = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

fn put_ci(r: &mut Vec<u8>, c: &CharInfo) {
    for v in [c.lb, c.rb, c.w, c.asc, c.desc] {
        p16(r, v as u16);
    }
    p16(r, 0);
}

impl Server {
    pub fn open_default_font(&mut self) {
        let f = self.cat.open("fixed").expect("fixed");
        self.fonts.insert(DEFAULT_FONT, Rc::new(f));
    }

    fn font_of(&self, id: u32) -> Result<Rc<Font>, XErr> {
        if let Some(f) = self.fonts.get(&id) {
            return Ok(f.clone());
        }
        // a GC can stand for its font
        if let Some(gc) = self.gcs.get(&id) {
            if let Some(f) = self.fonts.get(&gc.font) {
                return Ok(f.clone());
            }
        }
        Err(err(BAD_FONT, id))
    }

    /// The fixed part of QueryFont and ListFontsWithInfo replies (from byte
    /// 8), and the per-character table if there is one.
    fn font_info(&mut self, f: &Font) -> (Vec<u8>, Vec<CharInfo>, u32) {
        let font_atom = self.intern("FONT", false);
        let name_atom = self.intern(&f.name.to_ascii_uppercase(), false);
        let mut r = Vec::new();
        let Some(sp) = f.spec else {
            // the cursor font: glyphs 0..153, 16 x 16
            let ci = CharInfo {
                lb: 0,
                rb: 16,
                w: 16,
                asc: 16,
                desc: 0,
            };
            put_ci(&mut r, &ci);
            p32(&mut r, 0);
            put_ci(&mut r, &ci);
            p32(&mut r, 0);
            p16(&mut r, 0);
            p16(&mut r, 153);
            p16(&mut r, 0);
            p16(&mut r, 1); // one property: FONT
            r.extend_from_slice(&[0, 0, 0, 1]);
            p16(&mut r, 16);
            p16(&mut r, 0);
            return (r, Vec::new(), 0);
        };
        let (b1max, table): (u8, Vec<CharInfo>) =
            if !self.cat.has_variable_bounds(&sp) || (sp.spacing != 'p' && sp.unicode) {
                (if sp.unicode { 255 } else { 0 }, Vec::new())
            } else {
                let b1 = if sp.unicode { 0x25u8 } else { 0 };
                let mut t = Vec::new();
                for hi in 0..=b1 as u32 {
                    for lo in 0..256u32 {
                        let code = hi << 8 | lo;
                        t.push(if !sp.unicode && code < 32 {
                            CharInfo::default()
                        } else {
                            self.cat.info(f, code).unwrap_or_default()
                        });
                    }
                }
                (b1, t)
            };
        let (mut mn, mut mx) = if table.is_empty() {
            let c = if self.cat.has_variable_bounds(&sp) {
                self.cat.mono_envelope(&sp)
            } else {
                self.cat.info(f, 'M' as u32).unwrap_or_default()
            };
            (c, c)
        } else {
            (
                CharInfo {
                    lb: i16::MAX,
                    rb: i16::MAX,
                    w: i16::MAX,
                    asc: i16::MAX,
                    desc: i16::MAX,
                },
                CharInfo {
                    lb: i16::MIN,
                    rb: i16::MIN,
                    w: i16::MIN,
                    asc: i16::MIN,
                    desc: i16::MIN,
                },
            )
        };
        for c in table.iter().filter(|c| c.w != 0 || c.rb != c.lb) {
            mn = CharInfo {
                lb: mn.lb.min(c.lb),
                rb: mn.rb.min(c.rb),
                w: mn.w.min(c.w),
                asc: mn.asc.min(c.asc),
                desc: mn.desc.min(c.desc),
            };
            mx = CharInfo {
                lb: mx.lb.max(c.lb),
                rb: mx.rb.max(c.rb),
                w: mx.w.max(c.w),
                asc: mx.asc.max(c.asc),
                desc: mx.desc.max(c.desc),
            };
        }
        if mn.w == i16::MAX {
            mn = CharInfo::default();
            mx = CharInfo::default();
        }
        put_ci(&mut r, &mn);
        p32(&mut r, 0);
        put_ci(&mut r, &mx);
        p32(&mut r, 0);
        let (minc, maxc) = (0u16, 255u16);
        p16(&mut r, minc);
        p16(&mut r, maxc);
        p16(&mut r, 32); // default char: space
        p16(&mut r, 1); // one property: FONT
        p8(&mut r, 0); // left to right
        p8(&mut r, 0);
        p8(&mut r, b1max);
        p8(&mut r, 0);
        p16(&mut r, sp.ascent as u16);
        p16(&mut r, sp.descent as u16);
        let n = table.len() as u32;
        let _ = (font_atom, name_atom);
        (r, table, n)
    }

    pub fn font_request(&mut self, cid: u32, rq: &[u8]) -> XRes {
        match rq[0] {
            45 => {
                need(rq, 12)?;
                let (fid, n) = (g32(rq, 4), g16(rq, 8) as usize);
                need(rq, 12 + n)?;
                self.new_id(cid, fid)?;
                let name = latin1(rq, 12, n);
                let Some(f) = self.cat.open(&name) else {
                    if self.verbose {
                        eprintln!("crystalx: no font {:?}", name);
                    }
                    return Err(err(BAD_NAME, 0));
                };
                if self.verbose {
                    eprintln!("crystalx: font {:?} -> {}", name, f.name);
                }
                self.fonts.insert(fid, Rc::new(f));
                Ok(())
            }
            46 => {
                need(rq, 8)?;
                let f = g32(rq, 4);
                self.fonts.remove(&f).ok_or(err(BAD_FONT, f))?;
                Ok(())
            }
            47 => {
                need(rq, 8)?;
                let f = self.font_of(g32(rq, 4))?;
                let (info, table, n) = self.font_info(&f);
                let font_atom = self.intern("FONT", false);
                let name_atom = self.intern(&f.name.to_ascii_uppercase(), false);
                let mut r = vec![0u8; 8];
                r.extend_from_slice(&info);
                p32(&mut r, n);
                p32(&mut r, font_atom);
                p32(&mut r, name_atom);
                for c in &table {
                    put_ci(&mut r, c);
                }
                self.reply(cid, r);
                Ok(())
            }
            48 => {
                need(rq, 8)?;
                let f = self.font_of(g32(rq, 4))?;
                let mut n = (rq.len() - 8) / 2;
                if rq[1] != 0 && n > 0 {
                    n -= 1;
                }
                let text: Vec<u32> = (0..n)
                    .map(|i| (rq[8 + 2 * i] as u32) << 8 | rq[9 + 2 * i] as u32)
                    .collect();
                let (asc, desc) = f.spec.map_or((16, 0), |s| (s.ascent, s.descent));
                let (oa, od, w, l, rr) = self.cat.text_extents(&f, &text);
                let mut r = vec![0u8; 32];
                s16(&mut r, 8, asc as u16);
                s16(&mut r, 10, desc as u16);
                s16(&mut r, 12, oa as u16);
                s16(&mut r, 14, od as u16);
                s32(&mut r, 16, w as u32);
                s32(&mut r, 20, l as u32);
                s32(&mut r, 24, rr as u32);
                self.reply(cid, r);
                Ok(())
            }
            49 => {
                need(rq, 8)?;
                let (max, n) = (g16(rq, 4) as usize, g16(rq, 6) as usize);
                let names = self.cat.list(&latin1(rq, 8, n), max);
                if self.verbose {
                    eprintln!(
                        "crystalx: list fonts {:?}: {} ({:?})",
                        latin1(rq, 8, n),
                        names.len(),
                        names.first()
                    );
                }
                let mut r = vec![0u8; 32];
                s16(&mut r, 8, names.len() as u16);
                for nm in &names {
                    p8(&mut r, nm.len() as u8);
                    r.extend_from_slice(nm.as_bytes());
                }
                self.reply(cid, r);
                Ok(())
            }
            50 => {
                need(rq, 8)?;
                let (max, n) = (g16(rq, 4) as usize, g16(rq, 6) as usize);
                let names = self.cat.list(&latin1(rq, 8, n), max);
                let left = names.len();
                for (i, nm) in names.iter().enumerate() {
                    let Some(f) = self.cat.open(nm) else { continue };
                    let (info, _, _) = self.font_info(&f);
                    let font_atom = self.intern("FONT", false);
                    let name_atom = self.intern(&f.name.to_ascii_uppercase(), false);
                    let mut r = vec![0u8; 8];
                    r[1] = nm.len() as u8;
                    r.extend_from_slice(&info);
                    p32(&mut r, (left - i - 1) as u32); // replies still to come
                    p32(&mut r, font_atom);
                    p32(&mut r, name_atom);
                    r.extend_from_slice(nm.as_bytes());
                    self.reply(cid, r);
                }
                let r = vec![0u8; 60]; // the last: an empty name
                self.reply(cid, r);
                Ok(())
            }
            51 => Ok(()),
            52 => {
                let r = vec![0u8; 32];
                self.reply(cid, r);
                Ok(())
            }
            _ => Err(err(BAD_REQUEST, 0)),
        }
    }

    pub fn text_request(&mut self, _cid: u32, rq: &[u8]) -> XRes {
        need(rq, 16)?;
        let (d, gcid, x, y) = (g32(rq, 4), g32(rq, 8), gi16(rq, 12), gi16(rq, 14));
        let (pix, win) = self.drawable(d)?;
        let mut gc = self.gcs.get(&gcid).cloned().ok_or(err(BAD_GC, gcid))?;
        let wide = rq[0] == 75 || rq[0] == 77;
        let s = self.scale;
        if rq[0] >= 76 {
            // ImageText: the background box, then the text, both plain copies
            let n = rq[1] as usize;
            let text: Vec<u32> = if wide {
                (0..n)
                    .map(|i| (g8(rq, 16 + 2 * i) as u32) << 8 | g8(rq, 17 + 2 * i) as u32)
                    .collect()
            } else {
                (0..n).map(|i| g8(rq, 16 + i) as u32).collect()
            };
            let f = self.font_of(gc.font)?;
            let sp = f.spec.ok_or(err(BAD_MATCH, 0))?;
            let w = self.cat.width(&f, &text);
            let bgp = Paint {
                func: 3,
                pm: gc.pm,
                src: Src::Solid(gc.bg),
                clip: self.clip_of(&gc),
            };
            let spans: Vec<(i32, i32, i32)> = ((y - sp.ascent) * s..(y + sp.descent) * s)
                .map(|r| (r, x * s, (x + w) * s))
                .collect();
            self.paint_spans(&pix, win, bgp, &spans);
            let fgp = Paint {
                func: 3,
                pm: gc.pm,
                src: Src::Solid(gc.fg),
                clip: self.clip_of(&gc),
            };
            self.draw_text(&pix, win, &f, fgp, x, y, &text);
            return Ok(());
        }
        // PolyText: items of (length, delta, characters), or a font change
        let mut pos = 16;
        let mut pen = x;
        let size = if wide { 2 } else { 1 };
        while pos + 1 < rq.len() {
            let len = rq[pos] as usize;
            if len == 255 {
                if pos + 5 > rq.len() {
                    break;
                }
                let fid = u32::from_be_bytes([rq[pos + 1], rq[pos + 2], rq[pos + 3], rq[pos + 4]]);
                if !self.fonts.contains_key(&fid) {
                    return Err(err(BAD_FONT, fid));
                }
                gc.font = fid;
                self.gcs.get_mut(&gcid).unwrap().font = fid;
                pos += 5;
                continue;
            }
            let delta = rq[pos + 1] as i8 as i32;
            pos += 2;
            if pos + len * size > rq.len() {
                break;
            }
            let text: Vec<u32> = (0..len)
                .map(|i| {
                    if wide {
                        (rq[pos + 2 * i] as u32) << 8 | rq[pos + 2 * i + 1] as u32
                    } else {
                        rq[pos + i] as u32
                    }
                })
                .collect();
            pos += len * size;
            pen += delta;
            let f = self.font_of(gc.font)?;
            let paint = self.paint_of(&gc);
            pen = self.draw_text(&pix, win, &f, paint, pen, y, &text);
        }
        Ok(())
    }

    /// Draw text in font f with paint, on window win if it is one, else
    /// on pix; returns the pen's end.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        pix: &crate::raster::PixRef,
        win: Option<u32>,
        f: &Font,
        mut paint: Paint,
        x: i32,
        y: i32,
        text: &[u32],
    ) -> i32 {
        let (cov, end) = self.cat.coverage(f, self.scale, x, y, text);
        if let Some((bx, by, bw, bh, c)) = cov {
            match win {
                Some(w) => {
                    self.paint_win(w, paint, crate::layout::Marks::Cover(bx, by, bw, bh, &c))
                }
                None => {
                    paint.untangle(pix);
                    paint.coverage(&mut pix.borrow_mut(), bx, by, bw, bh, &c);
                }
            }
        }
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Passing over families by a pattern's start finds what a scan of
    /// every name finds.
    #[test]
    fn pruned_lookups_match_a_full_scan() {
        let cat = Catalog::new();
        let full = |pat: &str| {
            let mut out = Vec::new();
            cat.each_name("", &mut |n, s| {
                if glob(pat.as_bytes(), n.as_bytes()) {
                    out.push((n.to_string(), format!("{:?}", s())));
                }
                true
            });
            out
        };
        for pat in [
            "-adobe-helvetica-bold-r-normal--17-*-*-*-p-*-iso8859-1",
            "-misc-fixed-medium-r-semicondensed--13-120-75-75-c-60-iso8859-1",
            "-*-courier-*",
            "-adobe-symbol-*",
            "*-iso10646-1",
            "-b&h-lucida*",
            "-misc-*-bold-*",
        ] {
            let mut pruned = Vec::new();
            cat.each_name(literal(pat), &mut |n, s| {
                if glob(pat.as_bytes(), n.as_bytes()) {
                    pruned.push((n.to_string(), format!("{:?}", s())));
                }
                true
            });
            assert!(!pruned.is_empty(), "{pat}");
            assert_eq!(pruned, full(pat), "{pat}");
        }
        assert_eq!(
            cat.open("fixed").map(|f| f.name),
            Some("-misc-fixed-medium-r-semicondensed--13-120-75-75-c-60-iso8859-1".into())
        );
        assert_eq!(
            cat.list("-adobe-helvetica-medium-r-normal--12-*", 1).len(),
            1
        );
    }

    #[test]
    fn glass_uses_bitmaps_truecolor_uses_outlines() {
        let glass = Catalog::with_bitmaps(true);
        let tc = Catalog::with_bitmaps(false);

        let names = [
            "fixed",
            "-misc-fixed-medium-r-normal--13-*-*-*-c-*-iso10646-1",
            "-misc-fixed-bold-r-normal--13-*-*-*-c-*-iso10646-1",
            "-adobe-helvetica-medium-r-normal--11-*-*-*-p-*-iso8859-1",
            "-adobe-helvetica-medium-r-normal--12-*-*-*-p-*-iso8859-1",
            "-adobe-helvetica-bold-r-normal--12-*-*-*-p-*-iso8859-1",
            "-adobe-helvetica-bold-r-normal--17-*-*-*-p-*-iso8859-1",
            "-adobe-helvetica-bold-r-normal--25-*-*-*-p-*-iso8859-1",
            "-adobe-times-medium-r-normal--12-*-*-*-p-*-iso8859-1",
            "-adobe-courier-medium-r-normal--12-*-*-*-m-*-iso8859-1",
            "-b&h-lucida-medium-r-normal--12-*-*-*-p-*-iso8859-1",
            "-b&h-lucidatypewriter-medium-r-normal--12-*-*-*-m-*-iso8859-1",
        ];
        for n in names {
            let fg = glass.open(n).unwrap_or_else(|| panic!("glass open {n}"));
            assert!(
                fg.spec.unwrap().bmp.is_some(),
                "expected bitmap for {n} on glass"
            );
            let ft = tc.open(n).unwrap_or_else(|| panic!("tc open {n}"));
            assert!(
                ft.spec.unwrap().bmp.is_none(),
                "expected outline for {n} on depth 24"
            );
        }

        // Glass also accepts the real X11 `sans` add-style for b&h Lucida/LucidaTypewriter,
        // without changing depth 24 TrueColor's XLFD catalog.
        for n in [
            "-b&h-lucida-medium-r-normal-sans-12-*-*-*-p-*-iso8859-1",
            "-b&h-lucidatypewriter-medium-r-normal-sans-12-*-*-*-m-*-iso8859-1",
        ] {
            let fg = glass.open(n).unwrap_or_else(|| panic!("glass open {n}"));
            assert!(
                fg.spec.unwrap().bmp.is_some(),
                "expected bitmap for {n} on glass"
            );
            assert!(
                tc.open(n).is_none(),
                "TrueColor should preserve original XLFD names for {n}"
            );
        }

        // Courier reports actual ink bearings while keeping constant advance
        // (both for bitmap glyphs and centered DejaVu fallback glyphs)
        let cb12 = glass
            .open("-adobe-courier-bold-r-normal--12-*-*-*-m-*-iso8859-1")
            .unwrap();
        assert!(glass.has_variable_bounds(&cb12.spec.unwrap()));
        let ci_a = glass.info(&cb12, 'A' as u32).unwrap();
        assert_eq!(ci_a.w, 7);
        assert_eq!(ci_a.rb, 8);
        let (oa, od, w, l, rr) = glass.text_extents(&cb12, &['A' as u32]);
        assert_eq!(
            (oa, od, w, l, rr),
            (ci_a.asc as i32, ci_a.desc as i32, 7, ci_a.lb as i32, 8)
        );
        // Unicode Courier fallback (e.g. U+0100) measures centered outline bounds
        let cb13u = glass
            .open("-adobe-courier-bold-r-normal--13-*-*-*-m-*-iso10646-1")
            .unwrap();
        let ci_u0100 = glass.info(&cb13u, 0x0100).unwrap();
        assert_eq!(ci_u0100.w, 7);
        let (cov_u0100, _) = glass.coverage(&cb13u, 1, 0, 20, &[0x0100]);
        let (bx, by, bw, bh, _) = cov_u0100.unwrap();
        assert_eq!(ci_u0100.lb as i32, bx);
        assert_eq!(ci_u0100.rb as i32, bx + bw);
        assert_eq!(ci_u0100.asc as i32, 20 - by);
        assert_eq!(ci_u0100.desc as i32, by + bh - 20);
        // Unicode Courier keeps full U+0000..U+FFFF QueryFont range (max_byte1 = 255),
        // preserves fixed advance for missing Unicode glyphs (e.g. '中'), and its
        // mono_envelope covers every glyph in all fallback faces (including U+2387).
        let (_, _, w_cjk, _, _) =
            glass.text_extents(&cb13u, &['A' as u32, '中' as u32, 'A' as u32]);
        assert_eq!(w_cjk, 21);
        let env = glass.mono_envelope(&cb13u.spec.unwrap());
        assert_eq!(env.w, 7);
        for face in &glass.faces {
            for c in face.codepoints() {
                let ci = glass.info(&cb13u, c as u32).unwrap();
                assert_eq!(ci.w, 7);
                assert!(
                    env.lb <= ci.lb && env.rb >= ci.rb && env.asc >= ci.asc && env.desc >= ci.desc,
                    "envelope {:?} failed to cover U+{:04X} {:?}",
                    (env.lb, env.rb, env.asc, env.desc),
                    c as u32,
                    (ci.lb, ci.rb, ci.asc, ci.desc)
                );
            }
        }

        // Fixed-cell monospace aliases (e.g. LucidaTypewriter 12 -> 6x12) clip
        // fallback outlines to their reported cell bounds.
        let lt12 = glass
            .open("-b&h-lucidatypewriter-medium-r-normal-sans-12-*-*-*-m-*-iso10646-1")
            .unwrap();
        let lt_sp = lt12.spec.unwrap();
        let (cov_lt, pen_lt) = glass.coverage(&lt12, 1, 10, 20, &[0x0100]);
        assert_eq!(pen_lt, 10 + lt_sp.cell_w);
        let (bx, by, bw, bh, _) = cov_lt.unwrap();
        assert!(bx >= 10 && bx + bw <= 10 + lt_sp.cell_w);
        assert!(by >= 20 - lt_sp.ascent && by + bh <= 20 + lt_sp.descent);

        // QueryTextExtents preserves negative signed descent on glass, while
        // leaving depth 24 TrueColor's QueryTextExtents behavior unchanged.
        let h12 = glass
            .open("-adobe-helvetica-medium-r-normal--12-*-*-*-p-*-iso8859-1")
            .unwrap();
        let ci_ap = glass.info(&h12, '\'' as u32).unwrap();
        assert!(ci_ap.desc < 0);
        let (oa, od, w, l, rr) = glass.text_extents(&h12, &['\'' as u32]);
        assert_eq!(
            (oa, od, w, l, rr),
            (
                ci_ap.asc as i32,
                ci_ap.desc as i32,
                ci_ap.w as i32,
                ci_ap.lb as i32,
                ci_ap.rb as i32,
            )
        );
        assert_eq!(glass.text_extents(&h12, &[]), (0, 0, 0, 0, 0));
        let h12_tc = tc
            .open("-adobe-helvetica-medium-r-normal--12-*-*-*-p-*-iso8859-1")
            .unwrap();
        let (_, od_tc, _, _, _) = tc.text_extents(&h12_tc, &['\'' as u32]);
        assert_eq!(od_tc, 0);

        // Large display sizes and adobe-symbol fall back to TrueType even on glass
        let big = glass
            .open("-adobe-helvetica-bold-r-normal--48-*-*-*-p-*-iso8859-1")
            .unwrap();
        assert!(big.spec.unwrap().bmp.is_none());
        let sym = glass
            .open("-adobe-symbol-medium-r-normal--14-*-*-*-p-*-adobe-fontspecific")
            .unwrap();
        assert!(sym.spec.unwrap().bmp.is_none());

        // Bitmap coverage is strictly binary (0 or 255)
        let f12 = glass
            .open("-adobe-helvetica-medium-r-normal--12-*-*-*-p-*-iso8859-1")
            .unwrap();
        let text: Vec<u32> = "Hello".chars().map(|c| c as u32).collect();
        let (cov, pen) = glass.coverage(&f12, 1, 0, 12, &text);
        assert!(pen > 0);
        let (_, _, _, _, buf) = cov.unwrap();
        assert!(buf.iter().all(|&v| v == 0 || v == 255));
        assert!(buf.contains(&255));

        // Pruned lookups match full scan with bitmaps enabled too
        for pat in [
            "-b&h-lucidatypewriter-medium-r-normal-sans-12-*-*-*-m-*-iso8859-1",
            "-adobe-helvetica-bold-r-normal--17-*-*-*-p-*-iso8859-1",
            "-misc-fixed-medium-r-semicondensed--13-120-75-75-c-60-iso8859-1",
        ] {
            let mut full = Vec::new();
            glass.each_name("", &mut |n, s| {
                if glob(pat.as_bytes(), n.as_bytes()) {
                    full.push((n.to_string(), format!("{:?}", s())));
                }
                true
            });
            let mut pruned = Vec::new();
            glass.each_name(literal(pat), &mut |n, s| {
                if glob(pat.as_bytes(), n.as_bytes()) {
                    pruned.push((n.to_string(), format!("{:?}", s())));
                }
                true
            });
            assert!(!pruned.is_empty(), "{pat}");
            assert_eq!(pruned, full, "{pat}");
        }
    }
}
