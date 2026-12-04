//! The screen as the shared area (`area`) describes it, checked: the
//! grid, the font, the colour pairs, the cursor. `pio` makes the lines.
//!
//! The text sits in the middle of the screen (its left edge on a word),
//! black around it. A cell's glyph row comes from the font, its colours
//! from its pair. The cursor blinks at about 2 Hz. Until Linux has set the
//! grid up (`area`'s owner word), the screen shows a test pattern: the 16
//! VGA colours as bars inside a white frame.
//!
//! Everything here is inlined into core 1's DMA handler, which runs from
//! SRAM (and while Linux writes flash): nothing in it may call into flash.

use crate::area;

/// Lines made at a time: each active DMA block.
pub const LINES_PER_BLOCK: usize = 8;

/// The nearest RGB332 colour: red and green 0, 32, .. 224, blue 0, 64,
/// 128, 192. Rounded, not truncated: truncating made VGA's blue (170) 128,
/// a dark navy, and its greys yellow (blue 128 under red and green 160).
pub const fn rgb332(r: u8, g: u8, b: u8) -> u8 {
    const fn level(v: u8, step: u16, max: u16) -> u8 {
        let l = (v as u16 + step / 2) / step;
        (if l > max { max } else { l }) as u8
    }
    level(r, 32, 7) << 5 | level(g, 32, 7) << 2 | level(b, 64, 3)
}

/// The VGA text palette, by attribute colour (blue is bit 0): the test
/// pattern's colours.
pub const VGA_PALETTE: [u8; 16] = [
    rgb332(0, 0, 0),
    rgb332(0, 0, 170),
    rgb332(0, 170, 0),
    rgb332(0, 170, 170),
    rgb332(170, 0, 0),
    rgb332(170, 0, 170),
    rgb332(170, 85, 0),
    rgb332(170, 170, 170),
    rgb332(85, 85, 85),
    rgb332(85, 85, 255),
    rgb332(85, 255, 85),
    rgb332(85, 255, 255),
    rgb332(255, 85, 85),
    rgb332(255, 85, 255),
    rgb332(255, 255, 85),
    rgb332(255, 255, 255),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cursor {
    pub col: usize,
    pub row: usize,
    /// The cell lines it covers, from the top.
    pub first: usize,
    pub last: usize,
}

/// The screen as the shared area has it, checked.
pub struct Screen<'a> {
    pub grid: &'a [u16],
    pub font: &'a [u16],
    /// The colour pairs: fg << 16 | bg, RGB565.
    pub pairs: &'a [u32],
    /// None: Linux hasn't set a grid up (or it doesn't fit): the test pattern.
    pub text: Option<Text>,
    pub cursor: Option<Cursor>,
    pub blank: bool,
    pub frames: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Text {
    pub cols: usize,
    pub rows: usize,
    pub cw: usize,
    pub ch: usize,
}

#[inline(always)]
fn word(shared: &[u32], off: usize) -> u32 {
    // SAFETY: an in-bounds, aligned u32 that Linux may be writing; a torn
    // value is checked like any other.
    unsafe { core::ptr::read_volatile(shared.as_ptr().add(off / 4)) }
}

impl<'a> Screen<'a> {
    /// From the shared part of the area (`area::SHARED` bytes), for a
    /// `width` x `height` mode.
    #[inline(always)]
    pub fn from_shared(shared: &'a [u32], width: usize, height: usize) -> Screen<'a> {
        assert!(shared.len() * 4 >= area::SHARED as usize);
        let base = shared.as_ptr() as *const u8;
        // SAFETY: within `shared` (checked above) and aligned (u32 based).
        let grid = unsafe {
            core::slice::from_raw_parts(base.add(area::GRID) as *const u16, area::GRID_CELLS)
        };
        let font = unsafe {
            core::slice::from_raw_parts(
                base.add(area::FONT) as *const u16,
                area::FONT_GLYPHS * area::FONT_ROWS,
            )
        };
        let pairs = unsafe {
            core::slice::from_raw_parts(base.add(area::PAIRS_OFF) as *const u32, area::PAIRS)
        };
        let size = word(shared, area::GRID_SIZE_OFF);
        let cell = word(shared, area::CELL_OFF);
        let (cols, rows) = ((size & 0xffff) as usize, (size >> 16) as usize);
        let (cw, ch) = ((cell & 0xff) as usize, (cell >> 8 & 0xff) as usize);
        let fits = (1..=area::CELL_W_MAX).contains(&cw)
            && (1..=area::CELL_H_MAX).contains(&ch)
            && cols > 0
            && rows > 0
            && cols * cw <= width
            && rows * ch <= height
            && cols * rows <= area::GRID_CELLS;
        let text =
            (word(shared, area::OWNER_OFF) == 1 && fits).then_some(Text { cols, rows, cw, ch });
        let cur = word(shared, area::CURSOR_OFF);
        let shape = word(shared, area::CURSOR_SHAPE_OFF);
        let cursor = (shape & area::CURSOR_SHOWN != 0).then_some(Cursor {
            col: (cur & 0xffff) as usize,
            row: (cur >> 16) as usize,
            first: (shape & 0xff) as usize,
            last: (shape >> 8 & 0xff) as usize,
        });
        Screen {
            grid,
            font,
            pairs,
            text,
            cursor,
            blank: word(shared, area::FLAGS_OFF) & area::FLAG_BLANK != 0,
            frames: word(shared, area::FRAMES_OFF),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::vec;
    use std::vec::Vec;

    /// A shared area in a word buffer, with Linux's side filled in.
    pub struct Fake {
        pub words: Vec<u32>,
    }
    impl Default for Fake {
        fn default() -> Fake {
            Fake::new()
        }
    }
    impl Fake {
        pub fn new() -> Fake {
            Fake {
                words: vec![0; area::SHARED as usize / 4],
            }
        }
        pub fn set(&mut self, off: usize, v: u32) {
            self.words[off / 4] = v;
        }
        pub fn cell(&mut self, i: usize, v: u16) {
            let w = &mut self.words[(area::GRID + 2 * i) / 4];
            let sh = 16 * (i % 2);
            *w = (*w & !(0xffff << sh)) | u32::from(v) << sh;
        }
        pub fn glyph_row(&mut self, g: usize, r: usize, bits: u16) {
            let i = g * area::FONT_ROWS + r;
            let w = &mut self.words[(area::FONT + 2 * i) / 4];
            let sh = 16 * (i % 2);
            *w = (*w & !(0xffff << sh)) | u32::from(bits) << sh;
        }
        pub fn pair(&mut self, i: usize, fg: u16, bg: u16) {
            self.set(area::PAIRS_OFF + 4 * i, u32::from(fg) << 16 | u32::from(bg));
        }
        /// A grid, its pairs VGA's attributes (as the kernel's console has them).
        pub fn text(&mut self, cols: usize, rows: usize, cw: usize, ch: usize) {
            self.set(area::OWNER_OFF, 1);
            self.set(area::GRID_SIZE_OFF, (cols | rows << 16) as u32);
            self.set(area::CELL_OFF, (cw | ch << 8) as u32);
            for a in 0..area::PAIRS {
                let c = |i: usize| crate::pio::rgb565_of_332(VGA_PALETTE[i]) as u16;
                self.pair(a, c(a & 15), c(a >> 4));
            }
        }
    }

    #[test]
    fn a_grid_that_does_not_fit_is_ignored() {
        let mut f = Fake::new();
        f.text(80, 30, 8, 16);
        assert_eq!(
            Screen::from_shared(&f.words, 640, 480).text,
            Some(Text {
                cols: 80,
                rows: 30,
                cw: 8,
                ch: 16
            })
        );
        f.text(81, 30, 8, 16);
        assert!(Screen::from_shared(&f.words, 640, 480).text.is_none());
        f.text(160, 90, 8, 8);
        assert!(Screen::from_shared(&f.words, 1280, 720).text.is_none());
        f.text(80, 30, 17, 16);
        assert!(Screen::from_shared(&f.words, 1360, 480).text.is_none());
        // a grid that fits, but Linux hasn't taken the screen
        f.text(80, 30, 8, 16);
        f.set(area::OWNER_OFF, 0);
        assert!(Screen::from_shared(&f.words, 640, 480).text.is_none());
    }

    #[test]
    fn the_pairs_are_read() {
        let mut f = Fake::new();
        f.text(80, 30, 8, 16);
        f.pair(0x42, 0xf800, 0x001f);
        let s = Screen::from_shared(&f.words, 640, 480);
        assert_eq!(s.pairs.len(), area::PAIRS);
        assert_eq!(s.pairs[0x42], 0xf800_001f);
    }
}
